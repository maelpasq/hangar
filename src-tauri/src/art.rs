//! Images : cache disque des jaquettes (CDN Steam, Epic, GOG, Microsoft Store, SteamGridDB),
//! recherche Steam, icônes d'exe,
//! jaquettes personnalisées.

use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

const MAX_PARALLEL: usize = 6;
const MISS_TTL: Duration = Duration::from_secs(7 * 24 * 3600);
const MAX_IMAGE_BYTES: u64 = 25 * 1024 * 1024;

thread_local! {
    /// Vrai si une requête de ce thread a échoué pour une raison passagère
    /// (réseau absent, 429, 5xx) : son résultat ne doit pas être mis en cache.
    static TRANSIENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn note_error(e: &ureq::Error) {
    let passing = match e {
        ureq::Error::Status(code, _) => *code == 429 || *code >= 500,
        ureq::Error::Transport(_) => true,
    };
    if passing {
        TRANSIENT.with(|c| c.set(true));
    }
}

/// Exécute `f` et dit si une de ses requêtes a échoué pour une raison passagère.
/// Les appels imbriqués remontent aussi leur échec à l'appel englobant.
pub fn watch_transient<T>(f: impl FnOnce() -> T) -> (T, bool) {
    let prev = TRANSIENT.with(|c| c.replace(false));
    let out = f();
    let hit = TRANSIENT.with(|c| {
        let hit = c.get();
        c.set(prev || hit);
        hit
    });
    (out, hit)
}

/// Hash FNV-1a 64 bits (noms de fichiers du cache).
pub fn hash(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// Hôtes d'images autorisés (HTTPS uniquement) : CDN Steam, Epic, GOG, Microsoft Store, SteamGridDB.
const ALLOWED_SUFFIXES: &[&str] = &["steamstatic.com", "epicgames.com", "gog-statics.com", "steamgriddb.com"];
const ALLOWED_HOSTS: &[&str] = &[
    "store.steampowered.com",
    // Site officiel d'un jeu d'un autre PC, quand on l'installe ici (jamais en arrière-plan).
    "www.wikidata.org",
    "api.gog.com",
    "gamesdb.gog.com",
    "images.gog.com",
    "store-images.s-microsoft.com",
    "displaycatalog.mp.microsoft.com",
];

pub fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    if host.contains(':') || host.contains('@') {
        return false;
    }
    ALLOWED_HOSTS.contains(&host.as_str())
        || ALLOWED_SUFFIXES.iter().any(|s| host == *s || host.ends_with(&format!(".{s}")))
}

/// Site d'un jeu tel que Steam le donne (`http://jeu.com`, `www.jeu.com`...) passé en https ;
/// une adresse vide ou une page Steam ne compte pas.
fn website_link(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let rest = ["https://", "http://"]
        .iter()
        .find_map(|p| raw.get(..p.len()).filter(|h| h.eq_ignore_ascii_case(p)).map(|_| &raw[p.len()..]))
        .unwrap_or(raw);
    let url = crate::scanner::links::https(&format!("https://{rest}"))?;
    let host = url[8..].split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    let steam = ["steampowered.com", "steamcommunity.com"].iter().any(|s| host == *s || host.ends_with(&format!(".{s}")));
    (!steam).then_some(url)
}

/// Ce que la fiche Steam d'un jeu dit de son installation hors de Steam.
#[derive(Debug, Default, PartialEq, serde::Serialize)]
pub struct SteamFiche {
    pub website: Option<String>,
    /// Store du launcher que le jeu exige (`ubisoft`, `ea`, `battlenet`, `rockstar`, `riot`, `epic`).
    pub launcher: Option<&'static str>,
}

/// Launcher maison d'après la mention d'un compte tiers ou d'un DRM sur une fiche Steam
/// (« Ubisoft Connect launcher (Supports Linking to Steam Account) », « EA Account »...).
fn launcher_of_notice(notice: &str) -> Option<&'static str> {
    let n = notice.to_lowercase();
    let has = |w: &str| n.contains(w);
    if has("ubisoft") || has("uplay") {
        Some("ubisoft")
    } else if n.starts_with("ea ") || has("ea app") || has("ea account") || has("origin") {
        Some("ea")
    } else if has("battle.net") {
        Some("battlenet")
    } else if has("rockstar") {
        Some("rockstar")
    } else if has("riot") {
        Some("riot")
    } else if has("epic games") {
        Some("epic")
    } else {
        None
    }
}

/// Éléments Wikidata (`Q123`) d'une recherche dont le nom ou l'alias trouvé est exactement `target`.
fn wikidata_matches(v: &serde_json::Value, target: &str) -> Vec<String> {
    let same = |s: Option<&serde_json::Value>| s.and_then(|s| s.as_str()).is_some_and(|s| crate::scanner::norm(s) == target);
    let Some(items) = v.get("search").and_then(|s| s.as_array()) else { return vec![] };
    items
        .iter()
        .filter(|i| same(i.get("label")) || same(i.get("match").and_then(|m| m.get("text"))))
        .filter_map(|i| i.get("id")?.as_str())
        .filter(|id| id.len() > 1 && id.starts_with('Q') && id[1..].bytes().all(|b| b.is_ascii_digit()))
        .map(str::to_string)
        .take(5)
        .collect()
}

/// Adresse d'une redirection : absolue, ou relative à l'hôte de la requête.
fn redirect_target(from: &str, loc: &str) -> String {
    if loc.starts_with("https://") || loc.starts_with("http://") {
        return sanitize_url(loc);
    }
    let rest = from.strip_prefix("https://").unwrap_or(from);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if let Some(path) = loc.strip_prefix('/').filter(|p| !p.starts_with('/')) {
        return sanitize_url(&format!("https://{host}/{path}"));
    }
    // `//hote/...` (même schéma) ou relatif au dossier : on refuse plutôt que de deviner.
    String::new()
}

/// Encode les caractères qu'une URL ne peut pas contenir tels quels (espaces des images Epic...).
pub fn sanitize_url(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for c in url.chars() {
        if c.is_ascii_graphic() && c != '"' && c != '<' && c != '>' && c != '\\' {
            out.push(c);
        } else {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

/// Sémaphore simple : au plus N téléchargements simultanés.
struct Slots {
    used: Mutex<usize>,
    cv: Condvar,
}

impl Slots {
    fn acquire(&self) {
        let mut u = self.used.lock().unwrap_or_else(|p| p.into_inner());
        while *u >= MAX_PARALLEL {
            u = self.cv.wait(u).unwrap_or_else(|p| p.into_inner());
        }
        *u += 1;
    }
    fn release(&self) {
        let mut u = self.used.lock().unwrap_or_else(|p| p.into_inner());
        *u = u.saturating_sub(1);
        self.cv.notify_one();
    }
}

pub struct Art {
    img_dir: PathBuf,
    icon_dir: PathBuf,
    agent: ureq::Agent,
    slots: Slots,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SteamHit {
    pub id: u32,
    pub name: String,
}

fn fresh(path: &Path, ttl: Duration) -> bool {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map(|age| age < ttl)
        .unwrap_or(false)
}

impl Art {
    pub fn new(cache: &Path) -> Art {
        let img_dir = cache.join("img");
        let icon_dir = cache.join("icons");
        let _ = fs::create_dir_all(&img_dir);
        let _ = fs::create_dir_all(&icon_dir);
        Art {
            img_dir,
            icon_dir,
            // Redirections suivies à la main (`get`) : chaque saut doit rester sur un hôte autorisé.
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(8))
                .user_agent("Hangar/1.0")
                .redirects(0)
                .build(),
            slots: Slots { used: Mutex::new(0), cv: Condvar::new() },
        }
    }

    /// GET qui suit au plus 3 redirections, toutes vers des hôtes autorisés. Une redirection
    /// refusée renvoie la réponse 3xx (ni image ni JSON : traitée comme introuvable).
    /// La clé (`bearer`) ne part qu'avec la première requête.
    #[allow(clippy::result_large_err)] // même type que ureq::Request::call
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<ureq::Response, ureq::Error> {
        let mut url = url.to_string();
        let mut bearer = bearer;
        for _ in 0..3 {
            let mut req = self.agent.get(&url).set("Accept", "application/json, image/*");
            if let Some(k) = bearer.take() {
                req = req.set("Authorization", &format!("Bearer {k}"));
            }
            let r = req.call().inspect_err(note_error)?;
            let next = match r.header("location") {
                Some(loc) if (300..400).contains(&r.status()) => redirect_target(&url, loc),
                _ => return Ok(r),
            };
            if !allowed_url(&next) {
                log::warn!("redirection refusée (hôte non autorisé) depuis {url}");
                return Ok(r);
            }
            url = next;
        }
        self.agent.get(&url).call().inspect_err(note_error)
    }

    /// Chemin local d'une image distante, téléchargée si absente. `None` si introuvable.
    pub fn image(&self, url: &str) -> Option<PathBuf> {
        let url = &sanitize_url(url);
        if !allowed_url(url) {
            log::warn!("image refusée (hôte non autorisé) : {url}");
            return None;
        }
        let h = hash(url);
        let file = self.img_dir.join(format!("{h}.jpg"));
        let miss = self.img_dir.join(format!("{h}.miss"));
        if fs::metadata(&file).map(|m| m.len() > 0).unwrap_or(false) {
            return Some(file);
        }
        if fresh(&miss, MISS_TTL) {
            return None;
        }
        self.slots.acquire();
        let res = self.download(url, &file, &miss);
        self.slots.release();
        res
    }

    fn download(&self, url: &str, file: &Path, miss: &Path) -> Option<PathBuf> {
        // Un autre appel a pu le télécharger pendant l'attente.
        if file.exists() {
            return Some(file.to_path_buf());
        }
        match self.get(url, None) {
            Ok(resp) => {
                let ctype = resp.content_type().to_lowercase();
                if !ctype.starts_with("image/") {
                    let _ = fs::write(miss, b"");
                    return None;
                }
                let mut bytes = vec![];
                if resp.into_reader().take(MAX_IMAGE_BYTES).read_to_end(&mut bytes).is_err() || bytes.is_empty() {
                    return None;
                }
                let tmp = file.with_extension(format!("{}.tmp", crate::tracker::now_ms()));
                fs::write(&tmp, &bytes).ok()?;
                fs::rename(&tmp, file).ok()?;
                let _ = fs::remove_file(miss);
                Some(file.to_path_buf())
            }
            // 429 : trop de requêtes, l'image existe peut-être, on réessaiera.
            Err(ureq::Error::Status(code, _)) if (400..500).contains(&code) && code != 429 => {
                let _ = fs::write(miss, b"");
                None
            }
            Err(e) => {
                log::info!("image indisponible ({e}) : {url}");
                None
            }
        }
    }

    /// Appel JSON vers une API d'images autorisée. Erreur : code HTTP, ou 0 (réseau, JSON).
    pub fn get_json(&self, url: &str, bearer: Option<&str>) -> Result<serde_json::Value, u16> {
        if !allowed_url(url) {
            log::warn!("API refusée (hôte non autorisé) : {url}");
            return Err(0);
        }
        match self.get(url, bearer) {
            Ok(r) => r.into_json().map_err(|_| 0),
            Err(ureq::Error::Status(code, _)) => {
                log::debug!("API {code} : {url}");
                Err(code)
            }
            Err(e) => {
                log::info!("API indisponible ({e}) : {url}");
                Err(0)
            }
        }
    }

    fn store_search(&self, term: &str) -> Vec<SteamHit> {
        let url = format!("https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US", urlencode(term));
        let v: Option<serde_json::Value> = self.get(&url, None).ok().and_then(|r| r.into_json().ok());
        v.as_ref()
            .and_then(|v| v.get("items"))
            .and_then(|i| i.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|i| {
                        Some(SteamHit {
                            id: i.get("id")?.as_u64()? as u32,
                            name: i.get("name")?.as_str()?.to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Cherche l'ID Steam correspondant à un nom de jeu (nom exact normalisé, puis préfixe).
    pub fn resolve_steam_id(&self, name: &str) -> Option<u32> {
        let clean = clean_name(name);
        if clean.trim().is_empty() {
            return None;
        }
        pick_match(&self.store_search(&clean), &clean)
    }

    /// Comme `resolve_steam_id`, mais seulement sur un nom identique (après normalisation).
    pub fn resolve_steam_id_exact(&self, name: &str) -> Option<u32> {
        let clean = clean_name(name);
        let target = crate::scanner::norm(&clean);
        if target.is_empty() {
            return None;
        }
        self.store_search(&clean).into_iter().find(|h| crate::scanner::norm(&h.name) == target).map(|h| h.id)
    }

    /// Site officiel d'un jeu d'après sa fiche Steam (champ `website`), en https, et le launcher
    /// maison qu'elle exige (compte tiers, DRM : Ubisoft Connect, EA app...).
    /// Erreur : Steam injoignable (à retenter plus tard, contrairement à une fiche vide).
    pub fn official_site(&self, app_id: u32) -> Result<SteamFiche, String> {
        let url = format!("https://store.steampowered.com/api/appdetails?appids={app_id}&filters=basic&l=english&cc=US");
        let v = self.get_json(&url, None).map_err(|_| "Steam injoignable".to_string())?;
        let data = v.get(app_id.to_string()).and_then(|a| a.get("data"));
        let field = |k: &str| data.and_then(|d| d.get(k)?.as_str());
        let launcher = [field("ext_user_account_notice"), field("drm_notice")].into_iter().flatten().find_map(launcher_of_notice);
        Ok(SteamFiche { website: field("website").and_then(website_link), launcher })
    }

    /// Site officiel d'un jeu ou d'un logiciel (Lunar Client...) d'après Wikidata (propriété P856),
    /// seulement pour un élément dont le nom ou un alias est exactement celui du jeu.
    /// Le nom exact d'abord, puis des variantes plus courtes (« Modrinth App » -> « Modrinth »,
    /// « Jeu : sous-titre » -> « Jeu ») : le site d'une variante n'est gardé que si son domaine
    /// contient un mot de ce nom.
    pub fn wikidata_site(&self, name: &str) -> Result<Option<String>, String> {
        let down = |_| "Wikidata injoignable".to_string();
        for (i, variant) in site_names(name).iter().enumerate() {
            let target = crate::scanner::norm(variant);
            let url = format!(
                "https://www.wikidata.org/w/api.php?action=wbsearchentities&search={}&language=en&uselang=en&type=item&limit=7&format=json",
                urlencode(variant)
            );
            let v = self.get_json(&url, None).map_err(down)?;
            let ids = wikidata_matches(&v, &target);
            if ids.is_empty() {
                continue;
            }
            let url = format!(
                "https://www.wikidata.org/w/api.php?action=wbgetentities&ids={}&props=claims&format=json",
                ids.join("%7C")
            );
            let v = self.get_json(&url, None).map_err(down)?;
            let site = ids.iter().find_map(|id| {
                let claims = v.get("entities")?.get(id)?.get("claims")?.get("P856")?.as_array()?;
                claims.iter().find_map(|c| website_link(c.get("mainsnak")?.get("datavalue")?.get("value")?.as_str()?))
            });
            if let Some(site) = site.filter(|s| i == 0 || site_matches_name(s, variant)) {
                return Ok(Some(site));
            }
        }
        Ok(None)
    }

    /// 5 premiers résultats de recherche Steam ; un nombre est pris comme ID direct.
    pub fn search_steam(&self, query: &str) -> Vec<SteamHit> {
        let q = query.trim();
        if let Ok(id) = q.parse::<u32>() {
            return vec![SteamHit { id, name: format!("ID {id}") }];
        }
        if q.is_empty() {
            return vec![];
        }
        let mut hits = self.store_search(&clean_name(q));
        hits.truncate(5);
        hits
    }

    /// Icône 256 px d'un exe (PNG en cache), ou copie d'un logo d'image (Xbox).
    pub fn exe_icon(&self, path: &str) -> Option<PathBuf> {
        let lower = path.to_lowercase();
        let h = hash(&lower);
        if lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
            let src = find_image(Path::new(path))?;
            let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".into());
            let dest = self.icon_dir.join(format!("{h}.{ext}"));
            if !dest.exists() {
                fs::copy(&src, &dest).ok()?;
            }
            return Some(dest);
        }
        let dest = self.icon_dir.join(format!("{h}.png"));
        if dest.exists() {
            return Some(dest);
        }
        let miss = self.icon_dir.join(format!("{h}.miss"));
        if fresh(&miss, MISS_TTL) || !Path::new(path).exists() {
            return None;
        }
        match extract_icon_png(path) {
            Some(png) => {
                let tmp = dest.with_extension("tmp");
                fs::write(&tmp, png).ok()?;
                fs::rename(&tmp, &dest).ok()?;
                Some(dest)
            }
            None => {
                let _ = fs::write(&miss, b"");
                None
            }
        }
    }

    /// Jaquette importée par l'utilisateur, réduite en PNG opaque de 256 px de côté au plus (en
    /// cache), pour la présence Discord (l'API Hangar n'héberge que des PNG de cette taille).
    pub fn cover_thumb(&self, src: &Path) -> Option<PathBuf> {
        let dest = self.icon_dir.join(format!("{}-jaquette.png", hash(&src.to_string_lossy().to_lowercase())));
        if dest.exists() {
            return Some(dest);
        }
        let png = cover_thumb_png(&fs::read(src).ok()?)?;
        let tmp = dest.with_extension("tmp");
        fs::write(&tmp, png).ok()?;
        fs::rename(&tmp, &dest).ok()?;
        Some(dest)
    }
}

/// Image JPG, PNG ou WebP réduite pour tenir dans 256 × 256 (proportions gardées), en PNG RVB :
/// 256 × 256 × 3 octets au plus avant compression, sous la limite de 256 Ko de l'API.
fn cover_thumb_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > 256 || img.height() > 256 { img.thumbnail(256, 256) } else { img };
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(img.to_rgb8()).write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

#[cfg(test)]
mod cover_thumb_tests {
    #[test]
    fn jaquette_reduite_en_png_256() {
        let big = image::RgbImage::from_pixel(600, 900, image::Rgb([200, 30, 90]));
        let mut src = std::io::Cursor::new(vec![]);
        image::DynamicImage::ImageRgb8(big).write_to(&mut src, image::ImageFormat::Png).unwrap();
        let png = super::cover_thumb_png(&src.into_inner()).unwrap();
        let out = image::load_from_memory(&png).unwrap();
        assert!(out.width() <= 256 && out.height() == 256);
        assert!(png.len() <= 256 * 1024);
        assert!(super::cover_thumb_png(b"pas une image").is_none());
    }
}

/// Copie une image choisie par l'utilisateur dans le dossier des jaquettes.
pub fn import_cover(covers: &Path, game_id: &str, src: &str) -> Result<PathBuf, String> {
    let p = Path::new(src);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !["jpg", "jpeg", "png", "webp"].contains(&ext.as_str()) {
        return Err("Choisis une image JPG, PNG ou WebP.".into());
    }
    if !p.is_file() {
        return Err("Image introuvable.".into());
    }
    fs::create_dir_all(covers).map_err(|e| format!("Dossier des jaquettes inaccessible : {e}"))?;
    let h = hash(game_id);
    // Retire les anciennes copies faites par Hangar pour ce jeu (jamais l'original).
    if let Ok(rd) = fs::read_dir(covers) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with(&format!("{h}-")) {
                let _ = fs::remove_file(e.path());
            }
        }
    }
    let dest = covers.join(format!("{h}-{}.{ext}", crate::tracker::now_ms()));
    fs::copy(p, &dest).map_err(|e| format!("Copie impossible : {e}"))?;
    Ok(dest)
}

fn clean_name(name: &str) -> String {
    name.replace(['™', '®', '©'], "")
}

/// Mots de fin qui ne font pas partie du nom d'un jeu ou d'un logiciel sur Wikidata.
const GENERIC_TAIL: &[&str] = &[
    "app", "launcher", "client", "desktop", "for windows", "pc", "beta", "demo", "playtest", "edition",
    "definitive edition", "complete edition", "deluxe edition", "goty", "goty edition", "game of the year edition",
    "remastered", "enhanced edition", "standard edition", "special edition", "ultimate edition", "gold edition",
    "anniversary edition", "early access",
];

/// Noms à chercher pour trouver le site officiel d'un jeu, du plus exact au plus court (4 au plus) :
/// le nom sans ™ ni parenthèses, puis sans sous-titre, puis sans mot de fin générique (« App »...).
fn site_names(name: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut push = |s: &str| {
        let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
        let key = crate::scanner::norm(&s);
        let first = out.is_empty();
        if !key.is_empty() && (first || key.len() >= 3) && !out.iter().any(|o| crate::scanner::norm(o) == key) {
            out.push(s);
        }
    };
    let clean = clean_name(name);
    push(&clean);
    // Sans ce qui est entre parenthèses ou crochets (« (2019) », « [Beta] »).
    let mut bare = String::new();
    let mut depth = 0u32;
    for c in clean.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => bare.push(c),
            _ => {}
        }
    }
    push(&bare);
    // Sans sous-titre (« Jeu : Sous-titre », « Jeu - Sous-titre »).
    let short = [":", " - ", " – "].iter().filter_map(|sep| bare.find(sep)).min().map_or(bare.as_str(), |i| &bare[..i]);
    push(short);
    // Sans mot de fin générique, autant de fois que nécessaire (« Modrinth App » -> « Modrinth »).
    let mut core = short.trim().to_string();
    let ends_with = |s: &str, t: &str| {
        let at = s.len().checked_sub(t.len() + 1);
        at.is_some_and(|i| s.is_char_boundary(i) && s[i..].starts_with(' ') && s[i + 1..].eq_ignore_ascii_case(t))
    };
    while let Some(tail) = GENERIC_TAIL.iter().filter(|t| ends_with(&core, t)).max_by_key(|t| t.len()) {
        core.truncate(core.len() - tail.len());
        core = core.trim_end_matches([' ', '-', ':', ',']).to_string();
    }
    push(&core);
    out.truncate(4);
    out
}

/// Le domaine d'un site contient-il un mot du nom (4 lettres au moins) ? Garde-fou pour les
/// variantes raccourcies d'un nom, qui peuvent tomber sur un autre élément Wikidata.
fn site_matches_name(url: &str, name: &str) -> bool {
    let host = url.strip_prefix("https://").unwrap_or(url).split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    let host = host.replace(['-', '.'], "");
    let words: Vec<String> = name.split_whitespace().map(crate::scanner::norm).filter(|w| w.len() >= 4).collect();
    let whole = crate::scanner::norm(name);
    (whole.len() >= 3 && host.contains(&whole)) || words.iter().any(|w| host.contains(w.as_str()))
}

/// Choisit le résultat dont le nom normalisé est identique, sinon celui qui partage un préfixe.
pub fn pick_match(items: &[SteamHit], name: &str) -> Option<u32> {
    let target = crate::scanner::norm(name);
    items
        .iter()
        .find(|i| crate::scanner::norm(&i.name) == target)
        .or_else(|| {
            items.iter().find(|i| {
                let n = crate::scanner::norm(&i.name);
                n.len() > 3 && target.len() > 3 && (n.starts_with(&target) || target.starts_with(&n))
            })
        })
        .map(|i| i.id)
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Trouve une image existante (gère les variantes `.scale-XXX` des paquets Store).
fn find_image(p: &Path) -> Option<PathBuf> {
    if p.is_file() {
        return Some(p.to_path_buf());
    }
    let stem = p.file_stem()?.to_string_lossy().to_lowercase();
    let dir = p.parent()?;
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|f| {
            let n = f.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            n.starts_with(&format!("{stem}.")) && n.ends_with(".png") && !n.contains("contrast")
        })
        .max_by_key(|f| fs::metadata(f).map(|m| m.len()).unwrap_or(0))
}

/// Extrait l'icône d'un fichier en 256 px via IShellItemImageFactory et l'encode en PNG.
#[cfg(windows)]
fn extract_icon_png(path: &str) -> Option<Vec<u8>> {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
    };

    // SAFETY : appels COM/GDI classiques ; chaque ressource est libérée avant de sortir.
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| {
            let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
            let hbmp = factory.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
            let obj = HGDIOBJ(hbmp.0);
            let mut bm = BITMAP::default();
            if GetObjectW(obj, std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) == 0 {
                let _ = DeleteObject(obj);
                return None;
            }
            let (w, h) = (bm.bmWidth.max(1) as u32, bm.bmHeight.unsigned_abs().max(1));
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    biHeight: -(h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut px = vec![0u8; (w * h * 4) as usize];
            let dc = CreateCompatibleDC(None);
            let lines = GetDIBits(dc, hbmp, 0, h, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(obj);
            if lines == 0 {
                return None;
            }
            Some(encode_png(bgra_to_rgba(px), w, h))
        })();
        if init.is_ok() {
            CoUninitialize();
        }
        result.flatten()
    }
}

#[cfg(not(windows))]
fn extract_icon_png(path: &str) -> Option<Vec<u8>> {
    let exe = path.to_lowercase().ends_with(".exe");
    exe.then(|| crate::peicon::extract(Path::new(path))).flatten()
}

/// BGRA prémultiplié (GDI) vers RGBA. Sans canal alpha, l'image devient opaque.
#[cfg_attr(not(windows), allow(dead_code))]
fn bgra_to_rgba(mut px: Vec<u8>) -> Vec<u8> {
    let has_alpha = px.as_chunks::<4>().0.iter().any(|c| c[3] != 0);
    for c in px.as_chunks_mut::<4>().0 {
        c.swap(0, 2);
        if !has_alpha {
            c[3] = 255;
        } else if c[3] > 0 && c[3] < 255 {
            let a = c[3] as u32;
            for v in &mut c[..3] {
                *v = ((*v as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    px
}

#[cfg(windows)]
fn encode_png(rgba: Vec<u8>, w: u32, h: u32) -> Option<Vec<u8>> {
    let mut out = vec![];
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().ok()?;
        wr.write_image_data(&rgba).ok()?;
    }
    Some(out)
}

/// Teinte dominante d'une icône PNG, pour le dégradé de la jaquette générée : `[teinte 0-359,
/// saturation 0-100]`. Pixels opaques seulement, chacun pesé par sa saturation (le blanc, le gris
/// et le noir d'un contour comptent peu). Icône sans couleur : saturation basse, dégradé gris.
pub fn icon_tint(file: &Path) -> Option<[u16; 2]> {
    let mut dec = png::Decoder::new(std::io::BufReader::new(fs::File::open(file).ok()?));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let px = &buf[..info.buffer_size()];
    let step = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        _ => return None,
    };
    tint_of(px, step)
}

fn tint_of(px: &[u8], step: usize) -> Option<[u16; 2]> {
    // 36 cases de 10° : poids, et somme des couleurs pour la moyenne de la case gagnante.
    let mut weight = [0f64; 36];
    let mut sum = [[0f64; 3]; 36];
    let (mut opaque, mut sat_total) = (0f64, 0f64);
    for c in px.chunks_exact(step) {
        if step == 4 && c[3] < 128 {
            continue;
        }
        let (h, s, l) = hsl(c[0], c[1], c[2]);
        opaque += 1.0;
        // Presque noir ou presque blanc : pas de vraie teinte.
        let w = if !(0.08..=0.95).contains(&l) { 0.0 } else { s };
        sat_total += w;
        let k = ((h / 10.0) as usize).min(35);
        weight[k] += w;
        for i in 0..3 {
            sum[k][i] += c[i] as f64 * w;
        }
    }
    if opaque == 0.0 {
        return None;
    }
    let best = (0..36).max_by(|&a, &b| weight[a].total_cmp(&weight[b]))?;
    if weight[best] <= 0.0 {
        return Some([0, 0]);
    }
    let w = weight[best];
    let (h, s, _) = hsl((sum[best][0] / w) as u8, (sum[best][1] / w) as u8, (sum[best][2] / w) as u8);
    // Peu de pixels colorés sur l'ensemble : saturation ramenée d'autant.
    let colored = (sat_total / opaque * 2.5).min(1.0);
    Some([h.round() as u16 % 360, (s * colored * 100.0).round() as u16])
}

/// RGB vers (teinte en degrés, saturation 0-1, luminosité 0-1).
fn hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s.min(1.0), l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teinte_dominante_d_une_icone() {
        // Rouge vif majoritaire, contour noir et fond transparent ignorés.
        let mut px = vec![];
        px.extend([220, 30, 30, 255].repeat(60));
        px.extend([0, 0, 0, 255].repeat(30));
        px.extend([40, 90, 230, 0].repeat(100));
        px.extend([40, 90, 230, 255].repeat(10));
        let [h, s] = tint_of(&px, 4).unwrap();
        assert!(!(10..=350).contains(&h), "teinte {h}");
        assert!(s > 50, "saturation {s}");
        // Icône grise : pas de couleur.
        assert_eq!(tint_of(&[128, 128, 128, 255].repeat(10), 4), Some([0, 0]));
        assert_eq!(tint_of(&[1, 2, 3, 0].repeat(10), 4), None);
    }

    #[test]
    fn site_officiel_en_https() {
        assert_eq!(website_link("http://www.celestegame.com").as_deref(), Some("https://www.celestegame.com"));
        assert_eq!(website_link(" HTTPS://hollowknight.com/ ").as_deref(), Some("https://hollowknight.com/"));
        assert_eq!(website_link("www.outerwilds.com").as_deref(), Some("https://www.outerwilds.com"));
        assert_eq!(website_link(""), None);
        assert_eq!(website_link("pas un site"), None);
        assert_eq!(website_link("https://store.steampowered.com/app/1"), None);
        assert_eq!(website_link("javascript:alert(1)"), None);
    }

    #[test]
    fn launcher_d_une_fiche_steam() {
        assert_eq!(launcher_of_notice("Ubisoft Connect launcher (Supports Linking to Steam Account)"), Some("ubisoft"));
        assert_eq!(launcher_of_notice("EA Account (Supports Linking to Steam Account)"), Some("ea"));
        assert_eq!(launcher_of_notice("Battle.net Account "), Some("battlenet"));
        assert_eq!(launcher_of_notice("Rockstar Games (Supports Linking to Steam Account)"), Some("rockstar"));
        assert_eq!(launcher_of_notice("Denuvo Anti-tamper"), None);
        assert_eq!(launcher_of_notice("Theater account"), None);
    }

    #[test]
    fn wikidata_nom_exact() {
        let v = serde_json::json!({ "search": [
            { "id": "Q1", "label": "Lunar Client" },
            { "id": "Q2", "label": "GameMaker", "match": { "text": "Animo" } },
            { "id": "Q3", "label": "Lunar Clients" },
            { "id": "P4", "label": "Lunar Client" }
        ] });
        assert_eq!(wikidata_matches(&v, &crate::scanner::norm("Lunar Client")), vec!["Q1"]);
        assert_eq!(wikidata_matches(&v, &crate::scanner::norm("animo")), vec!["Q2"]);
    }

    #[test]
    fn variantes_du_nom() {
        assert_eq!(site_names("Modrinth App"), vec!["Modrinth App", "Modrinth"]);
        assert_eq!(site_names("Lunar Client"), vec!["Lunar Client", "Lunar"]);
        assert_eq!(site_names("The Witcher® 3: Wild Hunt"), vec!["The Witcher 3: Wild Hunt", "The Witcher 3"]);
        assert_eq!(
            site_names("Skyrim Special Edition (2016) - Definitive Edition"),
            vec!["Skyrim Special Edition (2016) - Definitive Edition", "Skyrim Special Edition - Definitive Edition", "Skyrim Special Edition", "Skyrim"]
        );
        assert_eq!(site_names("Hades"), vec!["Hades"]);
        assert_eq!(site_names("  "), Vec::<String>::new());
        assert_eq!(site_names("Éclair Launcher"), vec!["Éclair Launcher", "Éclair"]);
    }

    #[test]
    fn domaine_du_nom() {
        assert!(site_matches_name("https://modrinth.com", "Modrinth"));
        assert!(site_matches_name("https://www.thewitcher.com/fr", "The Witcher 3"));
        assert!(!site_matches_name("https://www.nasa.gov/", "Lunar"));
    }

    #[test]
    fn hotes_autorises() {
        assert!(allowed_url("https://shared.steamstatic.com/store_item_assets/steam/apps/1/library_hero.jpg"));
        assert!(allowed_url("https://cdn.cloudflare.steamstatic.com/steam/apps/1/header.jpg"));
        assert!(!allowed_url("http://cdn.cloudflare.steamstatic.com/x.jpg"));
        assert!(!allowed_url("https://steamstatic.com.evil.io/x.jpg"));
        assert!(!allowed_url("https://evil.io/steamstatic.com/x.jpg"));
        assert!(!allowed_url("https://user@cdn.steamstatic.com/x.jpg"));
        assert!(allowed_url("https://cdn1.epicgames.com/item/fn/x"));
        assert!(allowed_url("https://images-3.gog-statics.com/x.jpg"));
        assert!(allowed_url("https://images.gog.com/x.jpg?namespace=gamesdb"));
        assert!(allowed_url("https://store-images.s-microsoft.com/image/apps.1"));
        assert!(allowed_url("https://cdn2.steamgriddb.com/grid/a.png"));
        assert!(allowed_url("https://www.steamgriddb.com/api/v2/grids/steam/1"));
        assert!(!allowed_url("https://gog.com.evil.io/x.jpg"));
        assert!(!allowed_url("https://evil-gog.com/x.jpg"));
        assert!(!allowed_url("https://example.com/x.jpg"));
        let from = "https://cdn.cloudflare.steamstatic.com/steam/apps/1/header.jpg";
        assert_eq!(redirect_target(from, "/steam/apps/2/h.jpg"), "https://cdn.cloudflare.steamstatic.com/steam/apps/2/h.jpg");
        assert!(!allowed_url(&redirect_target(from, "https://evil.io/x.jpg")));
        assert!(!allowed_url(&redirect_target(from, "//evil.io/x.jpg")));
        assert!(!allowed_url(&redirect_target(from, "http://shared.steamstatic.com/x.jpg")));
    }

    #[test]
    fn url_nettoyee() {
        assert_eq!(sanitize_url("https://cdn1.epicgames.com/a b (c).jpg"), "https://cdn1.epicgames.com/a%20b%20(c).jpg");
        assert_eq!(sanitize_url("https://x.com/é"), "https://x.com/%C3%A9");
        assert_eq!(sanitize_url("https://x.com/a?b=1&c=%20"), "https://x.com/a?b=1&c=%20");
    }

    #[test]
    fn correspondance_steam() {
        let items = vec![
            SteamHit { id: 1, name: "Rocket League Sideswipe".into() },
            SteamHit { id: 252950, name: "Rocket League®".into() },
        ];
        assert_eq!(pick_match(&items, "Rocket League"), Some(252950));
        assert_eq!(pick_match(&items, "Rocket"), Some(1));
        assert_eq!(pick_match(&items, "Autre jeu"), None);
    }

    #[test]
    fn conversion_pixels() {
        let px = bgra_to_rgba(vec![10, 20, 30, 0, 1, 2, 3, 0]);
        assert_eq!(px, vec![30, 20, 10, 255, 3, 2, 1, 255]);
        let px = bgra_to_rgba(vec![0, 0, 128, 128, 0, 0, 0, 0]);
        assert_eq!(&px[..4], &[255, 0, 0, 128]);
    }

    #[test]
    fn jaquette_importee() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("img.PNG");
        fs::write(&src, b"png").unwrap();
        let covers = t.path().join("covers");
        let a = import_cover(&covers, "steam:1", &src.to_string_lossy()).unwrap();
        let b = import_cover(&covers, "steam:1", &src.to_string_lossy()).unwrap();
        assert!(!a.exists() || a == b);
        assert!(b.exists() && src.exists());
        assert!(import_cover(&covers, "x", "C:\\a.exe").is_err());
    }
}

#[cfg(all(test, windows))]
mod reel {
    #[test]
    #[ignore]
    fn icone_explorer() {
        let png = super::extract_icon_png(r"C:\Windows\explorer.exe").expect("icône");
        assert_eq!(&png[1..4], b"PNG");
        println!("icône : {} octets", png.len());
    }
}

#[cfg(test)]
mod reseau {
    /// Téléchargement réel depuis le CDN Steam : `cargo test reseau -- --ignored`.
    #[test]
    #[ignore]
    fn jaquette_et_recherche() {
        let t = tempfile::tempdir().unwrap();
        let art = super::Art::new(t.path());
        let ok = art.image("https://shared.steamstatic.com/store_item_assets/steam/apps/526870/library_600x900_2x.jpg");
        assert!(ok.is_some(), "jaquette Satisfactory");
        let miss = art.image("https://shared.steamstatic.com/store_item_assets/steam/apps/1/library_600x900_2x.jpg");
        assert!(miss.is_none());
        assert_eq!(art.resolve_steam_id("Hollow Knight"), Some(367520));
        assert!(art.search_steam("Factorio").iter().any(|h| h.id == 427520));
        assert_eq!(art.official_site(504230).map(|f| f.website), Ok(Some("https://www.celestegame.com".into())));
        assert_eq!(art.official_site(359550).map(|f| f.launcher), Ok(Some("ubisoft")));
        assert_eq!(art.wikidata_site("Lunar Client"), Ok(Some("https://www.lunarclient.com/".into())));
        assert_eq!(art.wikidata_site("Modrinth App"), Ok(Some("https://modrinth.com".into())));
    }
}
