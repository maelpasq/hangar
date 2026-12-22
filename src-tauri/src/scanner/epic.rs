//! Epic Games, deux launchers lus de la même façon (store « epic » dans les deux cas) :
//! - l'ancien : `%PROGRAMDATA%\Epic\EpicGamesLauncher\Data\Manifests\*.item` (JSON), jeux
//!   possédés dans `catcache.bin` ;
//! - le nouveau (fin 2026, installé dans `%LOCALAPPDATA%\Epic Games\Launcher`) : données dans
//!   `%LOCALAPPDATA%\com.epicgames.eglv2` : `installations.jsonl` (jeux installés),
//!   `cache\prod\catalog-cache.json` (catalogue) et `cache\prod\account\<id>\library-cache.json`
//!   (jeux du compte). En passant au nouveau, Epic désinstalle l'ancien et efface ses manifestes.
//!
//! Les liens `com.epicgames.launcher://apps/...` sont les mêmes pour les deux.

use crate::model::{uri, Game};
use base64::Engine;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Dossier de données du nouveau launcher Epic.
pub fn v2_dir() -> PathBuf {
    if cfg!(target_os = "macos") {
        return super::mac_support().join("com.epicgames.eglv2");
    }
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("com.epicgames.eglv2")
}

/// Liste des installations du nouveau launcher.
pub fn v2_installations() -> PathBuf {
    v2_dir().join("installations.jsonl")
}

/// Le nouveau launcher fait foi dès qu'il a écrit sa liste d'installations (il reprend à son
/// premier lancement les jeux de l'ancien).
pub fn is_v2() -> bool {
    v2_installations().is_file()
}

/// Manifestes `.item` de l'ancien launcher.
pub fn v1_manifests() -> PathBuf {
    if cfg!(target_os = "macos") {
        super::mac_support().join("Epic/EpicGamesLauncher/Data/Manifests")
    } else {
        super::program_data().join(r"Epic\EpicGamesLauncher\Data\Manifests")
    }
}

/// Windows : l'un des deux launchers Epic est-il installé ? (tag « Détecté »)
pub fn present_windows() -> bool {
    let local = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default());
    super::program_data().join(r"Epic\EpicGamesLauncher").is_dir()
        || local.join(r"Epic Games\Launcher\EpicGamesLauncher.exe").is_file()
        || is_v2()
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EpicItem {
    display_name: Option<String>,
    install_location: Option<String>,
    launch_executable: Option<String>,
    catalog_namespace: Option<String>,
    catalog_item_id: Option<String>,
    app_name: Option<String>,
    #[serde(default)]
    app_categories: Vec<String>,
    #[serde(default, rename = "bIsIncompleteInstall")]
    incomplete: bool,
    #[serde(default, rename = "MainGameAppName")]
    main_game_app_name: Option<String>,
    #[serde(default)]
    install_size: Option<u64>,
    #[serde(default)]
    app_version_string: Option<String>,
}

/// Lit un manifeste `.item`. Ignore les installations incomplètes, les DLC et les non-jeux.
pub fn parse_manifest(text: &str) -> Option<Game> {
    let it = serde_json::from_str::<EpicItem>(text).ok()?;
    if it.incomplete {
        return None;
    }
    if !it.app_categories.is_empty() && !it.app_categories.iter().any(|c| c == "games") {
        return None;
    }
    // Les DLC ont un MainGameAppName différent de leur AppName (vide = jeu principal)
    if let (Some(m), Some(a)) = (&it.main_game_app_name, &it.app_name) {
        if !m.is_empty() && m != a {
            return None;
        }
    }
    let (Some(name), Some(ns), Some(cid), Some(app)) =
        (it.display_name, it.catalog_namespace, it.catalog_item_id, it.app_name)
    else {
        return None;
    };
    let exe_path = match (&it.install_location, &it.launch_executable) {
        (Some(l), Some(x)) if !x.is_empty() => Some(Path::new(l).join(x).to_string_lossy().into_owned()),
        _ => None,
    };
    let mut g = Game::new(
        format!("epic:{app}"),
        name,
        "epic",
        uri(format!("com.epicgames.launcher://apps/{ns}%3A{cid}%3A{app}?action=launch&silent=true")),
    );
    g.install_dir = it.install_location;
    g.exe_path = exe_path;
    g.size_bytes = it.install_size.filter(|s| *s > 0);
    g.version = it.app_version_string.filter(|v| !v.is_empty());
    Some(g)
}

/// macOS : les données d'Epic restent après la suppression de l'app, on exige l'app elle-même.
/// Pas de launcher Epic sous Linux.
pub fn launcher_installed() -> bool {
    cfg!(windows) || (cfg!(target_os = "macos") && super::mac_app("Epic Games Launcher"))
}

pub fn detect() -> Vec<Game> {
    if !launcher_installed() {
        log::info!("Epic : launcher absent");
        return vec![];
    }
    if is_v2() {
        return detect_v2();
    }
    let dir = v1_manifests();
    let Ok(rd) = fs::read_dir(&dir) else {
        log::info!("Epic : pas de manifestes ({})", dir.display());
        return vec![];
    };
    let pending = pending_apps(&dir.join("Pending"));
    let mut out = vec![];
    for e in rd.flatten() {
        if !e.path().extension().map(|x| x.eq_ignore_ascii_case("item")).unwrap_or(false) {
            continue;
        }
        let Ok(t) = fs::read_to_string(e.path()) else { continue };
        match parse_manifest(&t) {
            Some(mut g) => {
                g.update_pending = g.id.strip_prefix("epic:").is_some_and(|a| pending.contains(a));
                out.push(g)
            }
            None => log::debug!("Epic : manifeste ignoré {}", e.path().display()),
        }
    }
    out
}

/// `Manifests\Pending` : le launcher y pose le manifeste d'un jeu dont la mise à jour est en cours.
pub fn pending_apps(dir: &Path) -> HashSet<String> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| fs::read_to_string(e.path()).ok())
        .filter_map(|t| serde_json::from_str::<EpicItem>(&t).ok()?.app_name)
        .collect()
}

/// Une installation du nouveau launcher : une ligne de `installations.jsonl` (la première est
/// un en-tête, sans `artifactId`). `artifactId` = l'AppName de l'ancien launcher.
#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct V2Install {
    pub installation_id: Option<String>,
    pub complete: bool,
    /// Une ligne précédente du journal était complète : le jeu est installé, même si la
    /// dernière ligne ne l'est plus (mise à jour ou réparation en cours).
    #[serde(skip)]
    pub was_complete: bool,
    pub dir: Option<String>,
    pub namespace: Option<String>,
    pub item_id: Option<String>,
    pub artifact_id: Option<String>,
    pub version: Option<String>,
    pub pending_version: Option<String>,
    pub launch_executable: Option<String>,
}

impl V2Install {
    pub fn app(&self) -> &str {
        self.artifact_id.as_deref().unwrap_or("")
    }

    /// Jeu installé, y compris pendant sa mise à jour (`complete` repasse alors à faux).
    pub fn installed(&self) -> bool {
        self.complete || self.was_complete || (self.updating() && self.version.as_deref().is_some_and(|v| !v.is_empty()))
    }

    /// Mise à jour téléchargée en ce moment (version visée différente de l'installée).
    pub fn updating(&self) -> bool {
        self.pending_version.as_deref().is_some_and(|p| !p.is_empty() && Some(p) != self.version.as_deref())
    }
}

/// État actuel de chaque jeu d'après `installations.jsonl`. C'est un journal : le launcher ajoute
/// une ligne à chaque changement (début et fin de mise à jour...), la dernière fait foi.
pub fn v2_entries(text: &str) -> Vec<V2Install> {
    let mut out: Vec<V2Install> = vec![];
    for mut e in text.lines().filter_map(|l| serde_json::from_str::<V2Install>(l.trim()).ok()) {
        if e.app().is_empty() {
            // En-tête, ou installation connue qui n'a plus de jeu (retirée).
            if e.installation_id.is_some() {
                out.retain(|o| o.installation_id != e.installation_id);
            }
            continue;
        }
        match out.iter_mut().find(|o| o.app() == e.app()) {
            Some(old) => {
                e.was_complete = old.installation_id == e.installation_id && (old.complete || old.was_complete);
                *old = e;
            }
            None => out.push(e),
        }
    }
    out
}

/// `cache/prod/catalog-cache.json` : `{ "items": { "<id>": { "item": { ...comme catcache } } } }`.
pub fn parse_v2_catalog(text: &str) -> Vec<CatItem> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return vec![] };
    let Some(items) = v.get("items").and_then(|i| i.as_object()) else { return vec![] };
    items.values().filter_map(|e| serde_json::from_value(e.get("item")?.clone()).ok()).collect()
}

/// `library-cache.json` du compte : (itemId des produits possédés, AppName -> titre).
pub fn parse_v2_library(text: &str) -> (HashSet<String>, HashMap<String, String>) {
    let mut owned = HashSet::new();
    let mut titles = HashMap::new();
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    for it in v.get("items").and_then(|i| i.as_array()).into_iter().flatten() {
        let app = &it["appId"];
        if let (Some(a), Some(t)) = (app["appName"].as_str(), it["title"].as_str()) {
            titles.insert(a.to_string(), t.to_string());
        }
        if it["owned"].as_bool() != Some(false) {
            if let Some(i) = app["itemId"].as_str() {
                owned.insert(i.to_string());
            }
        }
    }
    (owned, titles)
}

/// `cache/disk-size-cache.json` : AppName -> taille mesurée par le launcher.
pub fn parse_v2_sizes(text: &str) -> HashMap<String, u64> {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    v.get("entries")
        .and_then(|e| e.as_array())
        .into_iter()
        .flatten()
        .filter_map(|e| Some((e["app_id"]["appName"].as_str()?.to_string(), e["bytes"].as_f64()? as u64)))
        .collect()
}

/// Jeux installés d'après le nouveau launcher. Ignore les installations incomplètes, les
/// moteurs Unreal, les DLC et les non-jeux (d'après le catalogue local quand il connaît l'item).
/// Nom : catalogue, sinon bibliothèque du compte, sinon nom du dossier.
pub fn games_from_v2(
    entries: &[V2Install],
    catalog: &[CatItem],
    titles: &HashMap<String, String>,
    sizes: &HashMap<String, u64>,
) -> Vec<Game> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for e in entries.iter().filter(|e| e.installed()) {
        let (Some(ns), Some(item), app) = (e.namespace.as_deref(), e.item_id.as_deref(), e.app()) else { continue };
        // Identifiants placés dans l'URI du launcher : rien d'autre qu'alphanumérique, - et _.
        if ![ns, item, app].iter().all(|x| crate::accounts::safe_id(x, 128)) || ns == "ue" {
            continue;
        }
        let cat = catalog.iter().find(|c| c.id == item);
        if let Some(c) = cat {
            let not_game = !c.categories.is_empty() && !c.categories.iter().any(|p| p.path == "games");
            if not_game || c.main_game_item.as_ref().is_some_and(|m| !m.id.is_empty()) {
                continue;
            }
        }
        let folder = e.dir.as_deref().and_then(|d| Path::new(d).file_name()).map(|f| f.to_string_lossy().into_owned());
        let name = cat
            .map(|c| c.title.clone())
            .filter(|t| !t.is_empty())
            .or_else(|| titles.get(app).cloned())
            .or(folder)
            .filter(|n| !n.trim().is_empty());
        let Some(name) = name else { continue };
        if !seen.insert(app.to_string()) {
            continue;
        }
        let mut g = Game::new(
            format!("epic:{app}"),
            name,
            "epic",
            uri(format!("com.epicgames.launcher://apps/{ns}%3A{item}%3A{app}?action=launch&silent=true")),
        );
        g.exe_path = match (&e.dir, &e.launch_executable) {
            (Some(d), Some(x)) if !x.is_empty() => Some(Path::new(d).join(super::native_sep(x)).to_string_lossy().into_owned()),
            _ => None,
        };
        g.install_dir = e.dir.clone().filter(|d| !d.is_empty());
        g.size_bytes = sizes.get(app).copied().filter(|s| *s > 0);
        g.version = e.version.clone().filter(|v| !v.is_empty());
        g.update_pending = e.updating();
        out.push(g);
    }
    out
}

/// Fichiers `library-cache.json` des comptes connectés au nouveau launcher.
fn v2_libraries() -> Vec<PathBuf> {
    fs::read_dir(v2_dir().join(r"cache/prod/account"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("library-cache.json"))
        .filter(|p| p.is_file())
        .collect()
}

/// Catalogue local du nouveau launcher.
pub fn v2_catalog_path() -> PathBuf {
    v2_dir().join(r"cache/prod/catalog-cache.json")
}

/// Titres connus : bibliothèques des comptes, puis manifestes de l'ancien launcher repris à la
/// migration (`import-scan/v1-items`).
fn v2_titles() -> HashMap<String, String> {
    let mut titles = HashMap::new();
    let items = fs::read_dir(v2_dir().join(r"import-scan/v1-items")).into_iter().flatten().flatten();
    for t in items.filter_map(|e| fs::read_to_string(e.path()).ok()) {
        if let Ok(EpicItem { app_name: Some(a), display_name: Some(n), .. }) = serde_json::from_str(&t) {
            titles.insert(a, n);
        }
    }
    for p in v2_libraries() {
        titles.extend(fs::read_to_string(p).map(|t| parse_v2_library(&t).1).unwrap_or_default());
    }
    titles
}

fn detect_v2() -> Vec<Game> {
    let Ok(text) = fs::read_to_string(v2_installations()) else {
        log::info!("Epic : liste des installations illisible");
        return vec![];
    };
    let catalog = fs::read_to_string(v2_catalog_path()).map(|t| parse_v2_catalog(&t)).unwrap_or_default();
    let sizes = fs::read_to_string(v2_dir().join(r"cache/disk-size-cache.json"))
        .map(|t| parse_v2_sizes(&t))
        .unwrap_or_default();
    let games = games_from_v2(&v2_entries(&text), &catalog, &v2_titles(), &sizes);
    // Comme le launcher : un jeu dont le dossier a disparu n'est plus installé.
    games.into_iter().filter(|g| g.install_dir.as_deref().is_some_and(|d| Path::new(d).is_dir())).collect()
}

/// Jeux du compte d'après le nouveau launcher : catalogue local, limité aux produits possédés
/// quand la bibliothèque du compte est lisible.
fn owned_v2() -> Vec<Game> {
    let Ok(text) = fs::read_to_string(v2_catalog_path()) else {
        log::info!("Epic : pas de catalogue local");
        return vec![];
    };
    let mut items = parse_v2_catalog(&text);
    let owned: HashSet<String> = v2_libraries()
        .into_iter()
        .filter_map(|p| fs::read_to_string(p).ok())
        .flat_map(|t| parse_v2_library(&t).0)
        .collect();
    if !owned.is_empty() {
        items.retain(|it| owned.contains(&it.id));
    }
    games_from_items(items)
}

/// Emplacements possibles de `catcache.bin` (catalogue des produits du compte, JSON en base64).
pub fn catcache_paths() -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        return vec![super::mac_support().join("Epic/EpicGamesLauncher/Data/Catalog/catcache.bin")];
    }
    let mut paths = vec![super::program_data().join(r"Epic\EpicGamesLauncher\Data\Catalog\catcache.bin")];
    if let Ok(l) = std::env::var("LOCALAPPDATA") {
        paths.push(Path::new(&l).join(r"EpicGamesLauncher\Saved\Data\Catalog\catcache.bin"));
    }
    paths
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CatPath {
    path: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CatRef {
    id: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CatRelease {
    app_id: String,
    platform: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct CatItem {
    id: String,
    namespace: String,
    title: String,
    categories: Vec<CatPath>,
    main_game_item: Option<CatRef>,
    release_info: Vec<CatRelease>,
}

/// Jeux du catalogue local : catégorie « games », pas un DLC, disponibles sur ce système.
pub fn parse_catalog_games(raw: &[u8]) -> Vec<Game> {
    let clean: Vec<u8> = raw.iter().copied().filter(|c| !c.is_ascii_whitespace()).collect();
    let Ok(json) = base64::engine::general_purpose::STANDARD.decode(&clean) else { return vec![] };
    let Ok(items) = serde_json::from_slice::<Vec<CatItem>>(&json) else { return vec![] };
    games_from_items(items)
}

/// Entrées du catalogue Epic (local ou API) -> jeux à installer.
pub fn games_from_items(items: Vec<CatItem>) -> Vec<Game> {
    let platform = if cfg!(target_os = "macos") { "Mac" } else { "Windows" };
    let mut seen = HashSet::new();
    items
        .into_iter()
        .filter(|it| it.categories.iter().any(|c| c.path == "games"))
        .filter(|it| it.main_game_item.as_ref().is_none_or(|m| m.id.is_empty()))
        .filter_map(|it| {
            let rel = it.release_info.iter().find(|r| r.platform.iter().any(|p| p == platform))?;
            // Identifiants placés dans l'URI du launcher : rien d'autre qu'alphanumérique, - et _.
            let safe = [&it.namespace, &it.id, &rel.app_id].iter().all(|x| crate::accounts::safe_id(x, 128));
            if it.title.is_empty() || !safe || !seen.insert(rel.app_id.clone()) {
                return None;
            }
            let mut g = Game::new(
                format!("epic:{}", rel.app_id),
                it.title.clone(),
                "epic",
                uri(format!("com.epicgames.launcher://apps/{}%3A{}%3A{}?action=install", it.namespace, it.id, rel.app_id)),
            );
            g.not_installed = true;
            Some(g)
        })
        .collect()
}

/// Jeux du compte Epic (le scan retire ensuite ceux qui sont installés).
pub fn owned() -> Vec<Game> {
    if !launcher_installed() {
        return vec![];
    }
    if is_v2() {
        return owned_v2();
    }
    for p in catcache_paths() {
        if let Ok(raw) = fs::read(&p) {
            return parse_catalog_games(&raw);
        }
    }
    log::info!("Epic : pas de catalogue local");
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM: &str = r#"{
        "FormatVersion": 0,
        "bIsIncompleteInstall": false,
        "LaunchExecutable": "FortniteGame/Binaries/Win64/FortniteLauncher.exe",
        "DisplayName": "Fortnite",
        "InstallLocation": "C:\\Program Files\\Epic Games\\Fortnite",
        "CatalogNamespace": "fn",
        "CatalogItemId": "4fe75bbc5a674f4f9b356b5c90567da5",
        "AppName": "Fortnite",
        "MainGameAppName": "Fortnite",
        "AppCategories": ["public", "games", "applications"],
        "InstallSize": 32212254720
    }"#;

    #[test]
    fn mise_a_jour_en_cours() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("A.item"), ITEM).unwrap();
        fs::write(d.path().join("B.item"), "pas du json").unwrap();
        assert_eq!(pending_apps(d.path()), HashSet::from(["Fortnite".to_string()]));
        assert!(pending_apps(&d.path().join("absent")).is_empty());
    }

    #[test]
    fn jeu_complet() {
        let g = parse_manifest(ITEM).unwrap();
        assert_eq!(g.id, "epic:Fortnite");
        assert_eq!(g.name, "Fortnite");
        assert_eq!(
            g.launch.target,
            "com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true"
        );
        assert!(g.exe_path.unwrap().ends_with("FortniteLauncher.exe"));
        assert_eq!(g.launcher_name, "Epic Games Launcher");
        assert_eq!(g.size_bytes, Some(32_212_254_720));
    }

    #[test]
    fn main_game_app_name_vide_est_un_jeu() {
        // Cas réel : les manifestes récents laissent MainGameAppName vide.
        let g = parse_manifest(&ITEM.replace("\"MainGameAppName\": \"Fortnite\"", "\"MainGameAppName\": \"\""));
        assert_eq!(g.unwrap().id, "epic:Fortnite");
    }

    #[test]
    fn catalogue_des_jeux_possedes() {
        let items = r#"[
            { "id": "cid", "namespace": "calluna", "title": "Control",
              "categories": [{ "path": "games" }, { "path": "applications" }],
              "mainGameItem": { "namespace": "", "id": "" },
              "releaseInfo": [{ "appId": "Calluna", "platform": ["Windows", "Mac"] }] },
            { "id": "dlc", "namespace": "calluna", "title": "Control - DLC",
              "categories": [{ "path": "games" }], "mainGameItem": { "id": "cid" },
              "releaseInfo": [{ "appId": "CallunaDlc", "platform": ["Windows", "Mac"] }] },
            { "id": "tm", "namespace": "poodle", "title": "Twinmotion",
              "categories": [{ "path": "software" }],
              "releaseInfo": [{ "appId": "Tw", "platform": ["Windows", "Mac"] }] },
            { "id": "na", "namespace": "x", "title": "Sans release", "categories": [{ "path": "games" }] }
        ]"#;
        let raw = base64::engine::general_purpose::STANDARD.encode(items);
        let games = parse_catalog_games(raw.as_bytes());
        assert_eq!(games.len(), 1);
        let g = &games[0];
        assert_eq!(g.id, "epic:Calluna");
        assert!(g.not_installed);
        assert_eq!(g.launch.target, "com.epicgames.launcher://apps/calluna%3Acid%3ACalluna?action=install");
        assert_eq!(crate::artwork::epic_ids(&g.launch.target), Some(("cid".into(), "Calluna".into())));
        assert!(parse_catalog_games(b"pas du base64 !").is_empty());
    }

    /// Extrait d'un vrai `installations.jsonl` du nouveau launcher (0.133).
    const V2: &str = r#"{"version":1,"writtenAt":"2026-12-11T14:31:07Z","entries":4}
{"installationId":"6DF","complete":true,"dir":"D:\\Jeux\\SurvivingMars","platform":"Windows","namespace":"d759128018124dcabb1fbee9bb28e178","itemId":"20729b9176c241f0b617c5723e70ec2d","artifactId":"Ovenbird","version":"1.5_Fuglesang.1011166-Windows","tags":[""],"sidecar":{"revision":0},"launchCommand":"","launchExecutable":"MarsEpic.exe","writtenAt":"2026-12-11T14:30:37Z"}
{"installationId":"DC8","complete":false,"dir":"D:\\Jeux\\Fortnite","platform":"Windows","namespace":"fn","itemId":"4fe75bbc5a674f4f9b356b5c90567da5","artifactId":"Fortnite","version":"++Fortnite+Release-44.00-CL-1-Windows","pendingVersion":"++Fortnite+Release-44.00-CL-1-Windows","launchExecutable":"FortniteGame/Binaries/Win64/FortniteBootstrapper.exe"}
{"installationId":"AAA","complete":true,"dir":"D:\\Jeux\\Control","namespace":"calluna","itemId":"cid","artifactId":"Calluna","version":"1","pendingVersion":"2","launchExecutable":"Control.exe"}
{"installationId":"UE5","complete":true,"dir":"D:\\Epic\\UE_5.6","namespace":"ue","itemId":"73923380f4d944d5bcb6d77a0640d26d","artifactId":"UE_5.6","version":"5.6","launchExecutable":"Engine/Binaries/Win64/UnrealEditor.exe"}
pas du json
"#;

    const V2_CATALOG: &str = r#"{"items":{
        "20729b9176c241f0b617c5723e70ec2d":{"item":{"id":"20729b9176c241f0b617c5723e70ec2d","namespace":"d759128018124dcabb1fbee9bb28e178","title":"Surviving Mars","keyImages":[],"categories":[{"path":"public"},{"path":"games"}],"releaseInfo":[{"appId":"Ovenbird","platform":["Windows","Mac"],"compatibleApps":null}],"mainGameItem":null},"expiresAt":1,"cachedAt":1},
        "774e":{"item":{"id":"774e","namespace":"f27c","title":"Duskers","categories":[{"path":"games"}],"releaseInfo":[{"appId":"Dusk","platform":["Windows","Mac"]}],"mainGameItem":null}},
        "pasamoi":{"item":{"id":"pasamoi","namespace":"x","title":"Pas à moi","categories":[{"path":"games"}],"releaseInfo":[{"appId":"Nope","platform":["Windows","Mac"]}]}},
        "73923380f4d944d5bcb6d77a0640d26d":{"item":{"id":"73923380f4d944d5bcb6d77a0640d26d","namespace":"ue","title":"Unreal Engine","categories":[{"path":"engines"}],"releaseInfo":[{"appId":"UE_5.6","platform":["Windows"]}]}}
    },"schemaVersion":3,"locale":"fr"}"#;

    #[test]
    fn nouveau_launcher_jeux_installes() {
        let entries = v2_entries(V2);
        assert_eq!(entries.len(), 4, "en-tête et ligne illisible ignorés");
        let catalog = parse_v2_catalog(V2_CATALOG);
        let titles = HashMap::from([("Calluna".to_string(), "Control".to_string())]);
        let sizes = parse_v2_sizes(
            r#"{"entries":[{"app_id":{"namespaceId":"d7","itemId":"20","appName":"Ovenbird"},"bytes":7630784075.0,"measured_at_ms":1.0}]}"#,
        );
        let games = games_from_v2(&entries, &catalog, &titles, &sizes);
        let ids: Vec<&str> = games.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["epic:Ovenbird", "epic:Calluna"], "incomplet et moteur ignorés");
        let mars = &games[0];
        assert_eq!(mars.name, "Surviving Mars");
        assert_eq!(
            mars.launch.target,
            "com.epicgames.launcher://apps/d759128018124dcabb1fbee9bb28e178%3A20729b9176c241f0b617c5723e70ec2d%3AOvenbird?action=launch&silent=true"
        );
        assert_eq!(mars.install_dir.as_deref(), Some(r"D:\Jeux\SurvivingMars"));
        assert!(mars.exe_path.as_deref().unwrap().ends_with("MarsEpic.exe"));
        assert_eq!(mars.size_bytes, Some(7_630_784_075));
        assert_eq!(mars.version.as_deref(), Some("1.5_Fuglesang.1011166-Windows"));
        assert!(!mars.update_pending);
        let control = &games[1];
        assert_eq!(control.name, "Control", "titre de la bibliothèque, absent du catalogue");
        assert!(control.update_pending, "version visée différente");
        // Sans catalogue ni bibliothèque : nom du dossier (chemin Windows, illisible ailleurs).
        if cfg!(windows) {
            assert_eq!(games_from_v2(&entries, &[], &HashMap::new(), &HashMap::new())[0].name, "SurvivingMars");
        }
    }

    /// Le journal garde les anciennes lignes : seule la dernière de chaque jeu compte.
    #[test]
    fn nouveau_launcher_journal() {
        let line = |id: &str, complete: bool, version: &str, pending: &str| {
            format!(
                r#"{{"installationId":"{id}","complete":{complete},"dir":"D:\\Jeux\\Fortnite","namespace":"fn","itemId":"i","artifactId":"Fortnite","version":"{version}","pendingVersion":"{pending}","launchExecutable":"x.exe"}}"#
            )
        };
        let games = |lines: &[String]| games_from_v2(&v2_entries(&lines.join("\n")), &[], &HashMap::new(), &HashMap::new());
        let mut log = vec![line("A", false, "44.00", "44.00")];
        assert!(games(&log).is_empty(), "première installation en cours");
        log.push(line("A", true, "44.00", ""));
        log.push(line("A", false, "44.00", "44.10"));
        let g = games(&log);
        assert_eq!(g.len(), 1, "toujours installé pendant la mise à jour");
        assert!(g[0].update_pending);
        assert_eq!(games(&log[2..]).len(), 1, "journal raccourci pendant la mise à jour");
        log.push(line("A", true, "44.10", ""));
        let g = games(&log);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].version.as_deref(), Some("44.10"));
        assert!(!g[0].update_pending, "mise à jour terminée");
        assert!(v2_entries(&log.join("\n")).iter().all(|e| e.complete), "plus rien en téléchargement");
        log.push(line("A", false, "44.10", "44.10"));
        assert_eq!(games(&log).len(), 1, "réparation en cours");
        let mut removed = log.clone();
        removed.push(r#"{"installationId":"A"}"#.into());
        assert!(games(&removed).is_empty(), "installation retirée");
        log.push(line("B", false, "44.10", "44.10"));
        assert!(games(&log).is_empty(), "réinstallation en cours");
    }

    #[test]
    fn nouveau_launcher_dlc_et_non_jeux() {
        let line = |item: &str| {
            format!(r#"{{"complete":true,"dir":"D:\\Jeux\\X","namespace":"ns","itemId":"{item}","artifactId":"App","launchExecutable":"x.exe"}}"#)
        };
        let cat = parse_v2_catalog(
            r#"{"items":{"dlc":{"item":{"id":"dlc","title":"DLC","categories":[{"path":"games"}],"mainGameItem":{"id":"main"}}},
                         "app":{"item":{"id":"app","title":"Outil","categories":[{"path":"software"}]}}}}"#,
        );
        let (none, no_size) = (HashMap::new(), HashMap::new());
        assert!(games_from_v2(&v2_entries(&line("dlc")), &cat, &none, &no_size).is_empty());
        assert!(games_from_v2(&v2_entries(&line("app")), &cat, &none, &no_size).is_empty());
        assert_eq!(games_from_v2(&v2_entries(&line("inconnu")), &cat, &none, &no_size).len(), 1);
        assert!(games_from_v2(&v2_entries(&line("a%3Ab")), &cat, &none, &no_size).is_empty(), "identifiant douteux");
    }

    #[test]
    fn nouveau_launcher_jeux_possedes() {
        let (owned, titles) = parse_v2_library(
            r#"{"items":[{"appId":{"namespaceId":"f27c","itemId":"774e","appName":"Dusk"},"title":"Duskers","owned":true},
                         {"appId":{"namespaceId":"x","itemId":"pasamoi","appName":"Nope"},"title":"Pas à moi","owned":false}]}"#,
        );
        assert_eq!(owned, HashSet::from(["774e".to_string()]));
        assert_eq!(titles.get("Dusk").map(String::as_str), Some("Duskers"));
        let mut items = parse_v2_catalog(V2_CATALOG);
        assert_eq!(items.len(), 4);
        items.retain(|it| owned.contains(&it.id));
        let games = games_from_items(items);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].id, "epic:Dusk");
        assert!(games[0].not_installed);
        assert!(parse_v2_catalog("pas du json").is_empty());
    }

    #[test]
    fn ignore_dlc_incomplet_et_non_jeux() {
        assert!(parse_manifest(&ITEM.replace("\"MainGameAppName\": \"Fortnite\"", "\"MainGameAppName\": \"Autre\"")).is_none());
        assert!(parse_manifest(&ITEM.replace("\"bIsIncompleteInstall\": false", "\"bIsIncompleteInstall\": true")).is_none());
        assert!(parse_manifest(&ITEM.replace("\"games\", ", "")).is_none());
        assert!(parse_manifest("{ pas du json").is_none());
    }
}
