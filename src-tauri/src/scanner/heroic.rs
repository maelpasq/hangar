//! Heroic Games Launcher (Linux) : jeux Epic, GOG et Amazon, et jeux ajoutés à la main dans Heroic.
//! Heroic garde tout en JSON dans `~/.config/heroic` (ou le dossier de son Flatpak). Epic et GOG
//! gardent les identifiants qu'ils ont sous Windows (`epic:<app>`, `gog:<id>`) : favoris, temps
//! de jeu et synchronisation du compte Hangar suivent d'un système à l'autre.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use crate::accounts::enc;
use crate::linux::{config_home, flatpak_installed, home, in_path};
use crate::model::{uri, Game};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const NAME: &str = "Heroic";

/// Heroic est-il là ? (programme, Flatpak, ou données d'une AppImage de Heroic)
pub fn present() -> bool {
    in_path("heroic").is_some() || flatpak_installed("com.heroicgameslauncher.hgl") || !roots().is_empty()
}

fn roots() -> Vec<PathBuf> {
    [config_home().join("heroic"), home().join(".var/app/com.heroicgameslauncher.hgl/config/heroic")]
        .into_iter()
        .filter(|d| d.is_dir())
        .collect()
}

fn json(p: &Path) -> Value {
    let Ok(t) = fs::read(p) else { return Value::Null };
    serde_json::from_slice(&t).unwrap_or_else(|e| {
        log::warn!("Heroic : {} illisible ({e})", p.display());
        Value::Null
    })
}

fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v[k].as_str().map(str::trim).filter(|s| !s.is_empty())
}

/// Lien de lancement ; pour un jeu pas installé, Heroic propose de l'installer.
pub fn link(runner: &str, app: &str) -> String {
    format!("heroic://launch?appName={}&runner={runner}", enc(app))
}

/// (store de Hangar, préfixe d'identifiant) d'une source de Heroic.
fn store_of(runner: &str) -> (&'static str, &'static str) {
    match runner {
        "legendary" => ("epic", "epic:"),
        "gog" => ("gog", "gog:"),
        "nile" => ("local", "local:amazon-"),
        _ => ("local", "local:heroic-"),
    }
}

fn game(runner: &str, app: &str, title: &str) -> Game {
    let (store, prefix) = store_of(runner);
    let mut g = Game::new(format!("{prefix}{app}"), title.to_string(), store, uri(link(runner, app)));
    g.launcher_name = NAME.into();
    g
}

/// Bibliothèque en cache d'une source : (app, titre, version Linux native), sans les DLC.
fn library(v: &Value) -> Vec<(String, String, bool)> {
    let list = ["library", "games"].iter().find_map(|k| v[*k].as_array());
    list.into_iter()
        .flatten()
        .filter(|g| !g["install"]["is_dlc"].as_bool().unwrap_or(false))
        .filter_map(|g| {
            let app = text(g, "app_name")?;
            // Entrée technique que GOG ajoute à toutes les bibliothèques.
            if app == "gog-redist" {
                return None;
            }
            Some((app.to_string(), text(g, "title")?.to_string(), g["is_linux_native"].as_bool().unwrap_or(false)))
        })
        .collect()
}

/// Installés par legendary : `{ "<app>": { title, install_path, version, install_size, is_dlc } }`.
fn epic_installed(v: &Value) -> Vec<Game> {
    v.as_object()
        .into_iter()
        .flatten()
        .filter(|(_, g)| !g["is_dlc"].as_bool().unwrap_or(false))
        .filter_map(|(app, g)| {
            let mut out = game("legendary", app, text(g, "title")?);
            let dir = Path::new(text(g, "install_path")?);
            out.exe_path = text(g, "executable").map(|x| dir.join(x).to_string_lossy().into_owned());
            out.install_dir = Some(dir.to_string_lossy().into_owned());
            out.size_bytes = g["install_size"].as_u64().filter(|s| *s > 0);
            out.version = text(g, "version").map(String::from);
            Some(out)
        })
        .collect()
}

/// Installés par gogdl ou nile : liste d'objets, titres pris dans la bibliothèque en cache.
fn list_installed(runner: &str, list: &Value, titles: &HashMap<String, String>) -> Vec<Game> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter(|g| !g["is_dlc"].as_bool().unwrap_or(false))
        .filter_map(|g| {
            let app = text(g, "appName").or_else(|| text(g, "id"))?;
            let dir = text(g, "install_path").or_else(|| text(g, "path"))?;
            let folder = Path::new(dir).file_name()?.to_string_lossy().into_owned();
            let mut out = game(runner, app, titles.get(app).unwrap_or(&folder));
            out.install_dir = Some(dir.to_string());
            out.size_bytes = g["size"].as_u64().filter(|s| *s > 0);
            Some(out)
        })
        .collect()
}

/// Jeux ajoutés à la main dans Heroic.
fn sideloaded(v: &Value) -> Vec<Game> {
    v["games"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let mut out = game("sideload", text(g, "app_name")?, text(g, "title")?);
            out.exe_path = text(&g["install"], "executable").map(String::from);
            out.install_dir = text(g, "folder_name")
                .map(PathBuf::from)
                .or_else(|| Path::new(out.exe_path.as_deref()?).parent().map(Path::to_path_buf))
                .filter(|d| !crate::manage::broad_dir(d))
                .map(|d| d.to_string_lossy().into_owned());
            Some(out)
        })
        .collect()
}

/// Temps de jeu de Heroic (`store/timestamp.json`) : minutes et dates ISO.
fn playtimes(root: &Path, games: &mut [Game]) {
    let v = json(&root.join("store/timestamp.json"));
    for g in games {
        let app = g.id.split_once(':').map(|(_, k)| k.trim_start_matches("amazon-").trim_start_matches("heroic-"));
        let Some(t) = app.map(|a| &v[a]).filter(|t| t.is_object()) else { continue };
        g.store_play_ms = t["totalPlayed"].as_f64().filter(|m| *m > 0.0).map(|m| (m * 60_000.0) as u64);
        g.store_last_played = text(t, "lastPlayed").and_then(iso_ms);
    }
}

/// `2026-12-22T13:05:09.123Z` -> ms epoch (UTC).
pub fn iso_ms(s: &str) -> Option<u64> {
    let (d, t) = s.split_once(['T', ' '])?;
    let mut d = d.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = t.get(..8)?.split(':').map(|x| x.parse::<i64>().ok());
    let (h, min, sec) = (t.next()??, t.next()??, t.next()??);
    if !(1970..3000).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    // Jours depuis 1970 (algorithme civil de Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y / 400, y % 400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    u64::try_from((days * 86_400 + h * 3600 + min * 60 + sec) * 1000).ok()
}

/// Jeux d'un dossier de Heroic : installés d'abord, puis possédés.
fn read(root: &Path) -> Vec<Game> {
    let cache = |f: &str| library(&json(&root.join("store_cache").join(f)));
    let libs = [
        ("legendary", cache("legendary_library.json")),
        ("gog", cache("gog_library.json")),
        ("nile", cache("nile_library.json")),
    ];
    let titles = |i: usize| libs[i].1.iter().map(|(a, t, _)| (a.clone(), t.clone())).collect::<HashMap<_, _>>();
    // legendary de Heroic, sinon celui partagé avec la ligne de commande (anciennes versions).
    let epic = [root.join("legendaryConfig/legendary/installed.json"), root.with_file_name("legendary").join("installed.json")]
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| epic_installed(&json(&p)))
        .unwrap_or_default();
    let mut out = epic;
    out.extend(list_installed("gog", &json(&root.join("gog_store/installed.json"))["installed"], &titles(1)));
    out.extend(list_installed("nile", &json(&root.join("nile_config/nile/installed.json")), &titles(2)));
    out.extend(sideloaded(&json(&root.join("sideload_apps/library.json"))));
    // Dossier supprimé à la main : le jeu redevient « à installer ».
    out.retain(|g| g.install_dir.as_deref().is_none_or(|d| Path::new(d).is_dir()));
    let have: HashSet<String> = out.iter().map(|g| g.id.clone()).collect();
    for (runner, lib) in &libs {
        for (app, title, native) in lib {
            let mut g = game(runner, app, title);
            if !have.contains(&g.id) {
                g.not_installed = true;
                g.linux = *native;
                out.push(g);
            }
        }
    }
    playtimes(root, &mut out);
    out
}

pub fn detect() -> Vec<Game> {
    roots().iter().flat_map(|r| read(r)).collect()
}

/// Jeux Epic et GOG des comptes connectés dans Hangar : sous Linux, c'est Heroic qui les installe
/// (leurs launchers officiels n'existent pas).
pub fn adopt(games: &mut [Game]) {
    for g in games.iter_mut().filter(|g| g.launch.kind == "uri" && !g.launch.target.starts_with("heroic://")) {
        let runner = match g.store.as_str() {
            "epic" => "legendary",
            "gog" => "gog",
            _ => continue,
        };
        let Some((_, app)) = g.id.split_once(':') else { continue };
        g.launch = uri(link(runner, app));
        g.launcher_name = NAME.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, body: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    #[test]
    fn bibliotheque_heroic() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("heroic");
        let dir = |n: &str| {
            let d = t.path().join(n);
            fs::create_dir_all(&d).unwrap();
            serde_json::to_string(&d.to_string_lossy()).unwrap()
        };
        write(
            &root,
            "legendaryConfig/legendary/installed.json",
            &format!(
                r#"{{"Min":{{"title":"Hades","install_path":{},"executable":"x64/Hades.exe","version":"1.0","install_size":12,"is_dlc":false}},
                "Dlc":{{"title":"DLC","install_path":"/x","is_dlc":true}},
                "Parti":{{"title":"Parti","install_path":"/absent/parti","is_dlc":false}}}}"#,
                dir("Hades")
            ),
        );
        write(&root, "store_cache/legendary_library.json", r#"{"library":[{"app_name":"Min","title":"Hades"},{"app_name":"Parti","title":"Parti"},{"app_name":"D","title":"D","install":{"is_dlc":true}}]}"#);
        write(&root, "gog_store/installed.json", &format!(r#"{{"installed":[{{"appName":"1207","install_path":{},"is_dlc":false}}]}}"#, dir("Witcher")));
        write(&root, "store_cache/gog_library.json", r#"{"games":[{"app_name":"1207","title":"The Witcher"},{"app_name":"9","title":"Natif","is_linux_native":true},{"app_name":"gog-redist","title":"Redist"}]}"#);
        write(&root, "nile_config/nile/installed.json", "pas du json");
        write(&root, "store/timestamp.json", r#"{"Min":{"firstPlayed":"2026-01-01T00:00:00.000Z","lastPlayed":"2026-12-22T13:05:09.123Z","totalPlayed":90}}"#);
        let games = read(&root);
        let get = |id: &str| games.iter().find(|g| g.id == id).unwrap();
        assert_eq!(games.len(), 4);
        let h = get("epic:Min");
        assert!(!h.not_installed);
        assert_eq!(h.launch.target, "heroic://launch?appName=Min&runner=legendary");
        assert_eq!(h.launcher_name, "Heroic");
        assert_eq!(h.store_play_ms, Some(5_400_000));
        assert_eq!(h.store_last_played, Some(1_797_944_709_000));
        assert!(get("epic:Parti").not_installed, "dossier supprimé");
        assert_eq!(get("gog:1207").name, "The Witcher");
        assert!(get("gog:9").linux && get("gog:9").not_installed);
    }

    #[test]
    fn dates_iso() {
        assert_eq!(iso_ms("1970-01-02T00:00:01Z"), Some(86_401_000));
        assert_eq!(iso_ms("2024-02-29T12:00:00.000Z"), Some(1_709_208_000_000));
        assert_eq!(iso_ms("hier"), None);
    }

    #[test]
    fn jeux_des_comptes_confies_a_heroic() {
        let mut g = vec![
            Game::new("epic:Fn".into(), "F".into(), "epic", uri("com.epicgames.launcher://apps/x")),
            Game::new("steam:1".into(), "S".into(), "steam", uri("steam://install/1")),
        ];
        adopt(&mut g);
        assert_eq!(g[0].launch.target, "heroic://launch?appName=Fn&runner=legendary");
        assert_eq!(g[1].launch.target, "steam://install/1");
    }
}
