//! Jeux installés avec Lutris, itch et Bottles (Linux). Chacun garde sa bibliothèque dans un
//! fichier lisible ; le jeu se lance par un lien de son launcher.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use super::heroic::iso_ms;
use crate::accounts::enc;
use crate::linux::{config_home, data_home, home};
use crate::model::{uri, Game};
use rusqlite::{Connection, Row};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

fn first_file(paths: [PathBuf; 2]) -> Option<PathBuf> {
    paths.into_iter().find(|p| p.is_file())
}

/// Lit une base ; un fichier absent ou abîmé donne une liste vide.
fn from_db(name: &str, db: &Path, read: fn(&Connection) -> rusqlite::Result<Vec<Game>>) -> Vec<Game> {
    super::stats::open_galaxy(db).and_then(|c| read(&c)).unwrap_or_else(|e| {
        log::warn!("{name} : bibliothèque illisible ({e})");
        vec![]
    })
}

fn local(id: String, name: String, link: String, launcher: &str, dir: Option<PathBuf>) -> Game {
    let mut g = Game::new(id.to_lowercase(), name, "local", uri(link));
    g.launcher_name = launcher.into();
    g.install_dir = dir.filter(|d| d.is_dir()).map(|d| d.to_string_lossy().into_owned());
    g
}

/// Secondes epoch (0 : jamais) en millisecondes.
fn ms(secs: Option<i64>) -> Option<u64> {
    secs.and_then(|s| u64::try_from(s).ok()).filter(|s| *s > 0).map(|s| s * 1000)
}

pub fn lutris() -> Vec<Game> {
    first_file([data_home().join("lutris/pga.db"), home().join(".var/app/net.lutris.Lutris/data/lutris/pga.db")])
        .map(|p| from_db("Lutris", &p, read_lutris))
        .unwrap_or_default()
}

fn read_lutris(c: &Connection) -> rusqlite::Result<Vec<Game>> {
    let have: HashSet<String> =
        c.prepare("PRAGMA table_info(games)")?.query_map([], |r| r.get(1))?.flatten().collect();
    // Colonnes ajoutées au fil des versions de Lutris : absentes, elles valent NULL.
    let cols: Vec<String> = ["id", "name", "slug", "runner", "directory", "installed_at", "lastplayed", "playtime"]
        .iter()
        .map(|n| if have.contains(*n) { (*n).to_string() } else { "NULL".into() })
        .collect();
    let mut st = c.prepare(&format!("SELECT {} FROM games WHERE installed = 1", cols.join(", ")))?;
    let game = |r: &Row| -> rusqlite::Result<Option<Game>> {
        let id: i64 = r.get(0)?;
        let name = r.get::<_, Option<String>>(1)?.filter(|n| !n.trim().is_empty());
        // Jeux Steam : déjà trouvés par le détecteur Steam.
        let (Some(name), false) = (name, r.get::<_, Option<String>>(3)?.as_deref() == Some("steam")) else {
            return Ok(None);
        };
        let slug = r.get::<_, Option<String>>(2)?.filter(|s| !s.is_empty()).unwrap_or_else(|| id.to_string());
        let dir = r.get::<_, Option<String>>(4)?.map(PathBuf::from);
        let mut g = local(format!("local:lutris-{slug}"), name, format!("lutris:rungameid/{id}"), "Lutris", dir);
        g.installed_at = ms(r.get(5)?);
        g.store_last_played = ms(r.get(6)?);
        g.store_play_ms = r.get::<_, Option<f64>>(7)?.filter(|h| *h > 0.0).map(|h| (h * 3_600_000.0) as u64);
        Ok(Some(g))
    };
    // Une ligne illisible n'emporte pas les autres.
    let games = st.query_map([], game)?.flatten().flatten().collect();
    Ok(games)
}

pub fn itch() -> Vec<Game> {
    let db = config_home().join("itch/db/butler.db");
    if db.is_file() { from_db("itch", &db, read_itch) } else { vec![] }
}

fn read_itch(c: &Connection) -> rusqlite::Result<Vec<Game>> {
    let mut st = c.prepare(
        "SELECT c.id, c.game_id, g.title, c.seconds_run, c.last_touched_at, c.custom_install_folder, l.path, c.install_folder_name \
         FROM caves c JOIN games g ON g.id = c.game_id LEFT JOIN install_locations l ON l.id = c.install_location_id \
         WHERE COALESCE(g.classification, 'game') = 'game'",
    )?;
    let game = |r: &Row| -> rusqlite::Result<Option<Game>> {
        let cave: String = r.get(0)?;
        if !crate::accounts::safe_id(&cave, 64) {
            return Ok(None);
        }
        let text = |i: usize| r.get::<_, Option<String>>(i).map(|v| v.filter(|s| !s.is_empty()));
        let dir = match text(5)? {
            Some(custom) => Some(PathBuf::from(custom)),
            None => text(6)?.zip(text(7)?).map(|(base, folder)| Path::new(&base).join(folder)),
        };
        let id = format!("local:itch-{}", r.get::<_, i64>(1)?);
        let mut g = local(id, r.get(2)?, format!("itch://caves/{cave}/launch"), "itch", dir);
        g.store_play_ms = ms(r.get(3)?);
        g.store_last_played = text(4)?.as_deref().and_then(iso_ms);
        Ok(Some(g))
    };
    let games = st.query_map([], game)?.flatten().flatten().collect();
    Ok(games)
}

pub fn bottles() -> Vec<Game> {
    let flatpak = home().join(".var/app/com.usebottles.bottles/data/bottles/library.yml");
    first_file([data_home().join("bottles/library.yml"), flatpak])
        .and_then(|p| fs::read_to_string(p).ok())
        .map(|t| read_bottles(&t))
        .unwrap_or_default()
}

/// `library.yml` : une entrée par programme, avec son nom et un bloc `bottle` (nom, dossier).
/// shortcut: petit lecteur pour ce seul fichier, écrit par Bottles, plutôt qu'une dépendance YAML.
fn read_bottles(text: &str) -> Vec<Game> {
    let mut out: Vec<(Option<String>, Option<String>)> = vec![];
    // Retrait du bloc `bottle:` en cours.
    let mut block: Option<usize> = None;
    for l in text.lines() {
        let Some((k, v)) = l.trim().split_once(':') else { continue };
        let indent = l.len() - l.trim_start().len();
        if indent == 0 {
            out.push((None, None));
            block = None;
            continue;
        }
        if block.is_some_and(|b| indent <= b) {
            block = None;
        }
        let Some(cur) = out.last_mut() else { continue };
        let v = v.trim();
        let v = ['"', '\''].iter().find_map(|q| v.strip_prefix(*q)?.strip_suffix(*q)).unwrap_or(v);
        match (k, block) {
            ("bottle", None) => block = Some(indent),
            ("name", None) => cur.0 = Some(v.to_string()),
            ("name", Some(_)) => cur.1 = Some(v.to_string()),
            _ => {}
        }
    }
    out.into_iter()
        .filter_map(|(name, bottle)| Some((name.filter(|n| !n.is_empty())?, bottle.filter(|b| !b.is_empty())?)))
        .map(|(name, bottle)| {
            let link = format!("bottles:run/{}/{}", enc(&bottle), enc(&name));
            let mut g = local(format!("local:bottles-{bottle}-{name}"), name.clone(), link, "Bottles", None);
            // Bottles ne dit pas quel exécutable il lance : son nom est souvent celui du programme.
            g.process_names.push(format!("{name}.exe"));
            g
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(sql: &str) -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(sql).unwrap();
        c
    }

    #[test]
    fn bibliotheque_lutris() {
        let g = read_lutris(&db(
            "CREATE TABLE games (id INTEGER, name TEXT, slug TEXT, runner TEXT, directory TEXT, installed INTEGER, lastplayed INTEGER, playtime REAL);
             INSERT INTO games VALUES (2, 'Overwatch', 'overwatch', 'wine', '/absent', 1, 1700000000, 1.5), (3, 'Portal', 'portal', 'steam', '', 1, 0, 0),
               (4, 'Parti', 'parti', 'wine', '', 0, 0, 0), (5, 'Sans slug', NULL, NULL, NULL, 1, NULL, NULL);",
        ))
        .unwrap();
        assert_eq!(g.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), ["local:lutris-overwatch", "local:lutris-5"]);
        assert_eq!(g[0].launch.target, "lutris:rungameid/2");
        assert_eq!((g[0].store_play_ms, g[0].store_last_played), (Some(5_400_000), Some(1_700_000_000_000)));
        assert!(g[0].install_dir.is_none(), "dossier disparu");
        assert!(read_lutris(&db("")).is_err(), "base sans la table");
    }

    #[test]
    fn bibliotheque_itch() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir(t.path().join("celeste")).unwrap();
        let g = read_itch(&db(&format!(
            "CREATE TABLE caves (id TEXT, game_id INTEGER, last_touched_at DATETIME, seconds_run INTEGER, install_folder_name TEXT, install_location_id TEXT, custom_install_folder TEXT);
             CREATE TABLE games (id INTEGER, title TEXT, classification TEXT);
             CREATE TABLE install_locations (id TEXT, path TEXT);
             INSERT INTO caves VALUES ('ab-1', 4, '2024-02-29T12:00:00Z', 12, 'celeste', 'l', ''), ('ab-2', 5, NULL, 0, 'x', 'l', ''), ('../x', 4, NULL, 0, '', '', '');
             INSERT INTO games VALUES (4, 'Celeste', 'game'), (5, 'Un outil', 'tool');
             INSERT INTO install_locations VALUES ('l', '{}');",
            t.path().to_string_lossy().replace('\'', "''")
        )))
        .unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].launch.target, "itch://caves/ab-1/launch");
        assert_eq!((g[0].store_play_ms, g[0].store_last_played), (Some(12_000), Some(1_709_208_000_000)));
        assert!(g[0].install_dir.as_deref().unwrap().ends_with("celeste"));
    }

    #[test]
    fn bibliotheque_bottles() {
        let g = read_bottles(
            "0a-1:\n  bottle:\n    name: 'Mes Jeux'\n    path: Mes-Jeux\n  icon: x\n  id: 12\n  name: \"Game: X\"\n0a-2:\n  name: Seul\n",
        );
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].name, "Game: X");
        assert_eq!(g[0].launch.target, "bottles:run/Mes%20Jeux/Game%3A%20X");
        assert!(read_bottles("\u{0}: [\n - x").is_empty());
    }
}
