//! Linux : raccourcis `.desktop` de la catégorie Game (jeux de la distribution, Heroic, Lutris,
//! Bottles, itch, Flatpak...). Le jeu se lance par la commande de son raccourci.
//! Compilé partout (tests sous Windows), appelé seulement sous Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use crate::model::{exe, Game};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Launchers et outils rangés eux aussi dans la catégorie Game : ce ne sont pas des jeux.
const LAUNCHERS: &[&str] = &[
    "steam", "steam (runtime)", "steam native", "heroic games launcher", "heroic", "lutris", "bottles", "itch",
    "hangar", "hangar test", "protonup-qt", "protonplus", "gamehub", "minigalaxy", "playonlinux", "winetricks",
    "legendary", "mangojuice", "goverlay", "faugus launcher", "cartridges", "gamescope", "steamtinkerlaunch", "rare",
    "cachyos hello", "umu launcher",
];

/// Commandes qui enveloppent le vrai programme : le nom de processus est ailleurs.
const WRAPPERS: &[&str] = &["env", "sh", "bash", "flatpak", "xdg-open", "gio", "gtk-launch", "wine", "umu-run", "gamemoderun"];

/// Lit un `.desktop` et renvoie un jeu si c'en est un.
pub fn parse_entry(text: &str, path: &Path) -> Option<Game> {
    let kv = crate::linux::desktop_entry(text);
    let get = |k: &str| kv.get(k).copied().filter(|v| !v.is_empty());
    let yes = |k: &str| get(k).is_some_and(|v| v.eq_ignore_ascii_case("true"));
    if get("Type") != Some("Application") || yes("NoDisplay") || yes("Hidden") {
        return None;
    }
    if !get("Categories")?.split(';').any(|c| c == "Game") {
        return None;
    }
    let exec = get("Exec")?;
    // Raccourci créé par un launcher : son détecteur a déjà trouvé le jeu.
    if ["steam://", "heroic://", "lutris:", "itch://", "bottles-cli", "bottles:"].iter().any(|l| exec.contains(l)) {
        return None;
    }
    let name = get("Name[fr]").or(get("Name"))?.to_string();
    if LAUNCHERS.contains(&name.to_lowercase().as_str()) {
        return None;
    }
    let p = path.to_string_lossy().into_owned();
    let mut g = Game::new(format!("local:{}", p.to_lowercase()), name, "local", exe(path, ""));
    // Suivi du temps de jeu : le programme lancé, quand le raccourci ne passe pas par un intermédiaire.
    let first = crate::linux::exec_command(exec).into_iter().next().unwrap_or_default();
    let bin = Path::new(&first).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    if !bin.is_empty() && !WRAPPERS.contains(&bin.as_str()) {
        g.process_names.push(bin);
    }
    Some(g)
}

/// Dossiers de données du système, du plus prioritaire au moins prioritaire (XDG).
fn data_dirs() -> Vec<PathBuf> {
    let data_home = crate::linux::data_home();
    let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    let flatpak = data_home.join("flatpak/exports/share");
    let mut out = vec![data_home, flatpak];
    out.extend(data_dirs.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
    out.push(PathBuf::from("/var/lib/flatpak/exports/share"));
    // Souvent en double (Flatpak est déjà dans XDG_DATA_DIRS).
    let mut seen = HashSet::new();
    out.retain(|d| seen.insert(d.clone()));
    out
}

fn entries_in(dir: &Path, depth: u32, data: &[PathBuf], seen: &mut HashSet<String>, out: &mut Vec<Game>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth > 0 {
                entries_in(&p, depth - 1, data, seen, out);
            }
            continue;
        }
        if !p.extension().is_some_and(|x| x == "desktop") {
            continue;
        }
        // Même nom de fichier : le raccourci de l'utilisateur remplace celui du système (XDG).
        if !seen.insert(e.file_name().to_string_lossy().into_owned()) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&p) else { continue };
        if let Some(mut g) = parse_entry(&text, &p) {
            let icon = crate::linux::desktop_entry(&text).get("Icon").copied().unwrap_or_default();
            g.logo = crate::linux::icon_file(icon, data).map(|i| i.to_string_lossy().into_owned());
            out.push(g);
        }
    }
}

/// Détecteur Linux (vide ailleurs).
pub fn detect() -> Vec<Game> {
    let mut out = vec![];
    if cfg!(target_os = "linux") {
        let mut seen = HashSet::new();
        let data = data_dirs();
        for d in &data {
            entries_in(&d.join("applications"), 2, &data, &mut seen, &mut out);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Option<Game> {
        parse_entry(text, Path::new("/home/u/.local/share/applications/jeu.desktop"))
    }

    #[test]
    fn jeu_de_la_categorie_game() {
        let g = parse(
            "[Desktop Entry]\nType=Application\nName=SuperTuxKart\nName[fr]=SuperTuxKart FR\nExec=/usr/bin/supertuxkart %U\nCategories=Game;ArcadeGame;\n\n[Desktop Action Window]\nName=Autre\nExec=x",
        )
        .unwrap();
        assert_eq!(g.name, "SuperTuxKart FR");
        assert_eq!(g.store, "local");
        assert!(g.launch.target.ends_with("jeu.desktop"));
        assert_eq!(g.process_names, vec!["supertuxkart"]);
    }

    #[test]
    fn raccourcis_ignores() {
        let base = "[Desktop Entry]\nType=Application\nCategories=Game;\n";
        assert!(parse(&format!("{base}Name=Portal 2\nExec=steam steam://rungameid/620")).is_none(), "jeu Steam");
        assert!(parse(&format!("{base}Name=Steam\nExec=/usr/bin/steam %U")).is_none(), "launcher");
        assert!(parse(&format!("{base}Name=Caché\nExec=x\nNoDisplay=true")).is_none());
        assert!(parse("[Desktop Entry]\nType=Application\nName=Gimp\nExec=gimp\nCategories=Graphics;").is_none());
        assert!(parse(&format!("{base}Name=Hades\nExec=xdg-open heroic://launch/legendary/abc")).is_none(), "jeu Heroic");
        let flatpak = parse(&format!("{base}Name=STK\nExec=/usr/bin/flatpak run net.stk")).unwrap();
        assert!(flatpak.process_names.is_empty(), "lancé par un intermédiaire");
    }
}
