//! Explorateur de fichiers du mode manette : la boîte de choix du système ne se pilote pas à la
//! manette. Le backend liste les dossiers et valide le choix, qui devient un chemin autorisé
//! (`state::Granted`) comme avec les boîtes de `commands::pick`.

use crate::state::local_path;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;

/// Au-delà, la liste est coupée (dossier démesuré).
const MAX_ENTRIES: usize = 5000;
/// Taille maximale d'une image lue pour la page (avatar, bannière).
const MAX_IMAGE: u64 = 30 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Exe,
    Folder,
    Image,
}

#[derive(Debug, Serialize)]
pub struct Listing {
    pub path: Option<String>,
    /// Dossier parent ; `None` à la racine d'un disque (retour à la liste des disques).
    pub parent: Option<String>,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub dir: bool,
    /// Dossier courant (Bureau, Images...), pas un disque.
    pub place: bool,
}

impl Entry {
    pub fn root(name: &str, path: &Path, place: bool) -> Self {
        Entry { name: name.into(), path: path.to_string_lossy().into_owned(), dir: true, place }
    }
}

/// Paquet `.app` de macOS : un dossier, mais il se choisit comme un programme.
fn is_bundle(path: &Path) -> bool {
    cfg!(target_os = "macos") && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
}

/// Fichier que `kind` laisse choisir, d'après son extension.
fn wanted(path: &Path, kind: Kind) -> bool {
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    match kind {
        // Linux : les binaires des jeux n'ont souvent pas d'extension.
        Kind::Exe => cfg!(target_os = "linux") || ["exe", "lnk", "url", "bat"].contains(&ext.as_str()),
        Kind::Image => ["jpg", "jpeg", "png", "webp"].contains(&ext.as_str()),
        Kind::Folder => false,
    }
}

#[cfg(windows)]
fn hidden(item: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
    item.metadata().map_or(true, |m| m.file_attributes() & HIDDEN_OR_SYSTEM != 0)
}

#[cfg(not(windows))]
fn hidden(_: &std::fs::DirEntry) -> bool {
    false
}

fn check(path: &str) -> Result<&Path, String> {
    let p = Path::new(path);
    if !local_path(path) || !p.is_absolute() {
        return Err("Choisis un dossier de ce PC.".into());
    }
    Ok(p)
}

/// Contenu d'un dossier : ses dossiers, puis les fichiers que `kind` laisse choisir.
pub fn list(path: &str, kind: Kind) -> Result<Listing, String> {
    let dir = check(path)?;
    let items = std::fs::read_dir(dir).map_err(|_| "Ce dossier ne peut pas être ouvert.".to_string())?;
    let mut entries: Vec<Entry> = items
        .flatten()
        .filter(|i| !i.file_name().to_string_lossy().starts_with('.') && !hidden(i))
        .filter_map(|i| {
            let p = i.path();
            // Suit les liens et les jonctions (bibliothèque de jeux déplacée sur un autre disque).
            let is_dir = std::fs::metadata(&p).ok()?.is_dir();
            let bundle = is_dir && is_bundle(&p);
            if bundle && kind != Kind::Exe || !is_dir && !wanted(&p, kind) {
                return None;
            }
            Some(Entry {
                name: i.file_name().to_string_lossy().into_owned(),
                path: p.to_string_lossy().into_owned(),
                dir: is_dir && !bundle,
                place: false,
            })
        })
        .take(MAX_ENTRIES)
        .collect();
    entries.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
    Ok(Listing {
        path: Some(path.into()),
        parent: dir.parent().map(|p| p.to_string_lossy().into_owned()),
        entries,
    })
}

/// Disques de la machine.
pub fn drives() -> Vec<Entry> {
    #[cfg(windows)]
    {
        ('A'..='Z')
            .map(|c| (format!("{c}:"), format!("{c}:\\")))
            .filter(|(_, p)| Path::new(p).is_dir())
            .map(|(name, p)| Entry::root(&name, Path::new(&p), false))
            .collect()
    }
    #[cfg(not(windows))]
    {
        vec![Entry::root("Disque", Path::new("/"), false)]
    }
}

/// Le choix existe, est sur ce poste et correspond à ce qui était demandé.
pub fn check_pick(path: &str, kind: Kind) -> Result<(), String> {
    let p = check(path)?;
    let meta = std::fs::metadata(p).map_err(|_| "Ce fichier est introuvable.".to_string())?;
    let ok = match kind {
        Kind::Folder => meta.is_dir(),
        Kind::Exe if is_bundle(p) => meta.is_dir(),
        _ => meta.is_file() && wanted(p, kind),
    };
    ok.then_some(()).ok_or_else(|| "Ce fichier ne convient pas.".into())
}

/// Octets d'une image choisie dans l'explorateur.
pub fn read_image(path: &str) -> Result<Vec<u8>, String> {
    check_pick(path, Kind::Image)?;
    let mut data = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(MAX_IMAGE + 1).read_to_end(&mut data))
        .map_err(|_| "Cette image ne peut pas être lue.")?;
    if data.len() as u64 > MAX_IMAGE {
        return Err("Cette image est trop lourde (30 Mo au plus).".into());
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier() -> tempfile::TempDir {
        // Préfixe sans point : un dossier temporaire caché ne changerait rien au contenu listé.
        let d = tempfile::Builder::new().prefix("hangar").tempdir().unwrap();
        for s in ["Zelda", "abzu", ".cache"] {
            std::fs::create_dir(d.path().join(s)).unwrap();
        }
        for f in ["Jeu.EXE", "photo.png", "notes.txt", ".secret.png"] {
            std::fs::write(d.path().join(f), b"x").unwrap();
        }
        d
    }

    fn noms(d: &tempfile::TempDir, kind: Kind) -> Vec<String> {
        list(&d.path().to_string_lossy(), kind).unwrap().entries.into_iter().map(|e| e.name).collect()
    }

    #[test]
    fn dossiers_d_abord_puis_fichiers_voulus() {
        let d = dossier();
        assert_eq!(noms(&d, Kind::Image), ["abzu", "Zelda", "photo.png"]);
        assert_eq!(noms(&d, Kind::Folder), ["abzu", "Zelda"]);
        if !cfg!(target_os = "linux") {
            assert_eq!(noms(&d, Kind::Exe), ["abzu", "Zelda", "Jeu.EXE"]);
        }
    }

    #[test]
    fn chemins_refuses() {
        for p in ["\\\\serveur\\partage", "jeux", "", "../jeux"] {
            assert!(list(p, Kind::Folder).is_err(), "{p}");
            assert!(check_pick(p, Kind::Folder).is_err(), "{p}");
        }
    }

    #[test]
    fn parent_jusqu_au_disque() {
        let d = dossier();
        let l = list(&d.path().to_string_lossy(), Kind::Folder).unwrap();
        assert_eq!(l.parent.as_deref(), d.path().parent().map(|p| p.to_string_lossy()).as_deref());
        let disque = drives().into_iter().find_map(|e| list(&e.path, Kind::Folder).ok()).unwrap();
        assert_eq!(disque.parent, None);
    }

    #[test]
    fn choix_verifie() {
        let d = dossier();
        let p = |n: &str| d.path().join(n).to_string_lossy().into_owned();
        assert!(check_pick(&p("Zelda"), Kind::Folder).is_ok());
        assert!(check_pick(&p("photo.png"), Kind::Image).is_ok());
        assert!(check_pick(&p("photo.png"), Kind::Folder).is_err());
        assert!(check_pick(&p("notes.txt"), Kind::Image).is_err());
        assert!(check_pick(&p("absent.png"), Kind::Image).is_err());
        assert_eq!(read_image(&p("photo.png")).unwrap(), b"x");
    }
}
