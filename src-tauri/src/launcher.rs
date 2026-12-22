//! Lancement via ShellExecuteW (URI, shell:AppsFolder, exe avec arguments et dossier de travail).
//! Jamais `cmd /c start` : le `&` des URI Epic casse.

use crate::model::Launch;
use std::path::Path;

/// Empêche l'ouverture d'une fenêtre console pour les processus enfants.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Programme de Windows par son chemin complet (`%SystemRoot%` + `rel`) : appelé par son seul
/// nom, il serait d'abord cherché dans le dossier de Hangar.
pub fn windows_tool(rel: &str) -> std::path::PathBuf {
    let root = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).filter(|p| p.is_absolute());
    root.unwrap_or_else(|| std::path::PathBuf::from("C:/Windows")).join(rel)
}

/// Traduit un code de retour ShellExecute (<= 32) en message français.
pub fn shell_error(code: isize, target: &str) -> String {
    match code {
        0 | 8 => "Mémoire insuffisante pour lancer le jeu.".into(),
        2 => format!("Fichier introuvable : {target}"),
        3 => format!("Dossier introuvable : {target}"),
        5 => "Accès refusé par Windows. Essaie de lancer le jeu depuis son launcher.".into(),
        11 => "L'exécutable du jeu est invalide ou corrompu.".into(),
        26 | 32 => "Fichier en cours d'utilisation, réessaie dans un instant.".into(),
        27 | 31 => "Aucune application n'est associée à ce lien : le launcher du jeu est-il installé ?".into(),
        28..=30 => "Windows n'a pas répondu à temps, réessaie.".into(),
        _ => format!("Impossible de lancer le jeu (code {code})."),
    }
}

#[cfg(windows)]
pub fn shell_open(target: &str, args: &str, cwd: Option<&str>, verb: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    let (t, a, v) = (w(target), w(args), w(verb));
    let c = cwd.filter(|c| Path::new(c).is_dir()).map(w);
    // SAFETY : chaînes UTF-16 terminées par zéro, vivantes pendant tout l'appel.
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            v.as_ptr(),
            t.as_ptr(),
            if args.is_empty() { std::ptr::null() } else { a.as_ptr() },
            c.as_ref().map(|c| c.as_ptr()).unwrap_or(std::ptr::null()),
            SW_SHOWNORMAL,
        )
    };
    let code = r as isize;
    if code > 32 {
        Ok(())
    } else {
        Err(shell_error(code, target))
    }
}

#[cfg(not(windows))]
pub fn shell_open(target: &str, args: &str, cwd: Option<&str>, _verb: &str) -> Result<(), String> {
    unix_open(target, args, cwd)
}

/// macOS et Linux : un binaire est lancé directement, le reste (URI, `.app`, dossier) passe par
/// `open` (macOS) ; Linux a ses propres règles (`linux.rs`).
/// Compilé partout pour être vérifié par `cargo clippy` sous Windows.
#[cfg_attr(windows, allow(dead_code))]
fn unix_open(target: &str, args: &str, cwd: Option<&str>) -> Result<(), String> {
    use std::process::Command;
    if cfg!(target_os = "linux") {
        return if Path::new(target).is_file() { crate::linux::run_file(target, args, cwd, None) } else { crate::linux::open_uri(target) };
    }
    // shortcut: arguments découpés aux espaces (pas de guillemets), suffisant pour Riot et les jeux locaux.
    let args: Vec<&str> = args.split_whitespace().collect();
    if Path::new(target).is_file() {
        let mut c = Command::new(target);
        c.args(&args);
        if let Some(d) = cwd.filter(|d| Path::new(d).is_dir()) {
            c.current_dir(d);
        }
        return c.spawn().map(|_| ()).map_err(|e| format!("Impossible de lancer le jeu : {e}"));
    }
    let mut c = Command::new("open");
    c.arg(target);
    if !args.is_empty() {
        c.arg("--args").args(&args);
    }
    match c.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(_) => Err("Aucune application n'est associée à ce lien : le launcher du jeu est-il installé ?".into()),
        Err(e) => Err(format!("Impossible de lancer le jeu : {e}")),
    }
}

/// Ouvre une cible. Un lien `steam://` passe par `steam.exe -silent` (comme le protocole de
/// Windows, `-- "lien"`) : Steam démarre dans la zone de notification sans ouvrir sa fenêtre.
fn open(target: &str, args: &str, cwd: Option<&str>) -> Result<(), String> {
    #[cfg(windows)]
    if target.starts_with("steam://") && args.is_empty() {
        if let Some(steam) = crate::scanner::steam::steam_root().map(|r| r.join("steam.exe")) {
            return shell_open(&steam.to_string_lossy(), &format!("-silent -- \"{target}\""), None, "open");
        }
    }
    shell_open(target, args, cwd, "open")
}

/// Chemin dans le dossier d'une app du Microsoft Store (`...\WindowsApps\Nom_Version_Archi_Ressource_Editeur\reste`) :
/// (nom, archi, éditeur, reste). Le dossier porte la version : il change à chaque mise à jour de l'app.
fn package_parts(path: &str) -> Option<(String, String, String, String)> {
    let p = path.replace('/', "\\");
    let at = p.to_lowercase().find("\\windowsapps\\")? + "\\windowsapps\\".len();
    let (full, rest) = p[at..].split_once('\\').unwrap_or((&p[at..], ""));
    let parts: Vec<&str> = full.split('_').collect();
    if parts.len() != 5 || parts[0].is_empty() || parts[4].is_empty() {
        return None;
    }
    Some((parts[0].into(), parts[2].into(), parts[4].into(), rest.into()))
}

/// Même chemin dans la version installée de l'app du Store, si l'ancien n'existe plus.
#[cfg(windows)]
pub fn current_package_path(path: &str) -> Option<String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    if Path::new(path).exists() {
        return None;
    }
    let (name, arch, publisher, rest) = package_parts(path)?;
    let repo = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages")
        .ok()?;
    let (pre, post) = (format!("{name}_").to_lowercase(), format!("_{publisher}").to_lowercase());
    let mut found: Vec<(bool, String)> = repo
        .enum_keys()
        .flatten()
        .filter(|k| k.to_lowercase().starts_with(&pre) && k.to_lowercase().ends_with(&post))
        .filter_map(|k| {
            let root: String = repo.open_subkey(&k).ok()?.get_value("PackageRootFolder").ok()?;
            let full = if rest.is_empty() { root } else { format!("{}\\{rest}", root.trim_end_matches('\\')) };
            let same_arch = package_parts(&full).is_some_and(|(_, a, _, _)| a.eq_ignore_ascii_case(&arch));
            Path::new(&full).exists().then_some((same_arch, full))
        })
        .collect();
    // La même architecture d'abord.
    found.sort_by_key(|(same, _)| !*same);
    found.into_iter().next().map(|(_, p)| p)
}

#[cfg(not(windows))]
pub fn current_package_path(_path: &str) -> Option<String> {
    None
}

/// Jeu ajouté depuis le dossier d'une app du Store qui s'est mise à jour depuis : ses chemins
/// suivent la version installée. Vrai si un chemin a changé.
pub fn follow_package(g: &mut crate::model::Game) -> bool {
    if g.launch.kind != "exe" {
        return false;
    }
    let Some(target) = current_package_path(&g.launch.target) else { return false };
    log::info!("{} : app du Store mise à jour, lancée depuis {target}", g.id);
    g.launch.target = target;
    for p in [&mut g.launch.cwd, &mut g.install_dir].into_iter().flatten() {
        if let Some(n) = current_package_path(p) {
            *p = n;
        }
    }
    true
}

/// Lance un jeu. Sous Linux, un jeu lancé directement porte son identifiant dans son
/// environnement : le suivi le retrouve même derrière Wine, un script ou Flatpak.
pub fn launch_game(g: &crate::model::Game) -> Result<(), String> {
    if cfg!(target_os = "linux") && g.launch.kind == "exe" && Path::new(&g.launch.target).is_file() {
        return crate::linux::run_file(&g.launch.target, &g.launch.args, g.launch.cwd.as_deref(), Some(&g.id));
    }
    launch(&g.launch)
}

/// Lance une cible selon sa description.
pub fn launch(l: &Launch) -> Result<(), String> {
    if l.target.trim().is_empty() {
        return Err("Ce jeu n'a pas de cible de lancement.".into());
    }
    if l.kind == "exe" && !Path::new(&l.target).exists() {
        return Err(format!("Exécutable introuvable : {}", l.target));
    }
    open(&l.target, &l.args, l.cwd.as_deref())
}

pub fn open_folder(path: &str) -> Result<(), String> {
    let path = current_package_path(path).unwrap_or_else(|| path.to_string());
    if !Path::new(&path).is_dir() {
        return Err("Dossier introuvable.".into());
    }
    shell_open(&path, "", None, "explore")
}

/// Où se désinstalle un jeu : (cible à ouvrir, message pour l'utilisateur).
/// Steam a un lien direct ; GOG Galaxy ouvre la page du jeu ; Epic ouvre son launcher ;
/// les autres jeux Windows sont dans Paramètres > Applications installées.
pub fn uninstall_target(g: &crate::model::Game) -> Result<(String, String), String> {
    let name = &g.name;
    let id = g.id.split_once(':').map(|(_, x)| x).unwrap_or("");
    let digits = !id.is_empty() && id.chars().all(|c| c.is_ascii_digit());
    match g.store.as_str() {
        "steam" if digits => Ok((format!("steam://uninstall/{id}"), format!("Confirme la désinstallation de {name} dans la fenêtre de Steam."))),
        "gog" if digits && g.launcher_name == "GOG Galaxy" => Ok((
            format!("goggalaxy://openGameView/{id}"),
            format!("Désinstalle {name} depuis sa page dans GOG Galaxy (menu Gérer)."),
        )),
        _ if cfg!(target_os = "linux") => linux_uninstall(g),
        "epic" => Ok(("com.epicgames.launcher://".into(), format!("Désinstalle {name} depuis la bibliothèque d'Epic Games."))),
        _ if !cfg!(windows) => {
            // macOS : le jeu se désinstalle en le mettant à la corbeille : on ouvre son dossier.
            let app = g.install_dir.as_deref().unwrap_or(&g.launch.target);
            let dir = Path::new(app).parent().filter(|d| d.is_dir()).ok_or("Dossier du jeu introuvable.")?;
            Ok((dir.to_string_lossy().into_owned(), format!("Mets {name} à la corbeille depuis ce dossier.")))
        }
        _ => Ok((
            "ms-settings:appsfeatures".into(),
            format!("Désinstalle {name} depuis les Applications installées de Windows."),
        )),
    }
}

/// Linux : launcher du jeu, gestionnaire de paquets pour un raccourci du système, ou son dossier.
fn linux_uninstall(g: &crate::model::Game) -> Result<(String, String), String> {
    let name = &g.name;
    if let Some(home) = linux_home(g) {
        return Ok((home.into(), format!("Désinstalle {name} depuis {}.", g.launcher_name)));
    }
    if g.launch.target.ends_with(".desktop") {
        return Err(format!("{name} vient de ta distribution ou de Flatpak : désinstalle-le depuis ta logithèque."));
    }
    let dir = g.install_dir.as_deref().map(Path::new).or_else(|| Path::new(&g.launch.target).parent());
    let dir = dir.filter(|d| d.is_dir()).ok_or("Dossier du jeu introuvable.")?;
    // Le dossier parent, pour mettre à la corbeille celui du jeu.
    let shown = dir.parent().unwrap_or(dir);
    Ok((shown.to_string_lossy().into_owned(), format!("Mets le dossier de {name} à la corbeille.")))
}

/// Lien qui ouvre le launcher Linux d'un jeu, d'après son lien de lancement.
fn linux_home(g: &crate::model::Game) -> Option<&'static str> {
    match g.launch.target.split(':').next()? {
        "heroic" => Some("heroic://"),
        "lutris" => Some("lutris:"),
        "itch" => Some("itch://library/installed"),
        "bottles" => Some("bottles:"),
        _ => None,
    }
}

/// Où se met à jour un jeu : (cible à ouvrir, message). La cible réveille le launcher, que le
/// voile (`veil`) garde invisible : il télécharge la mise à jour en arrière-plan.
/// Les launchers sans page de mises à jour (Ubisoft, EA, Battle.net, Riot) mettent leurs jeux
/// à jour au lancement : on le dit.
pub fn update_target(g: &crate::model::Game) -> Result<(String, String), String> {
    let name = &g.name;
    let id = g.id.split_once(':').map(|(_, x)| x).unwrap_or("");
    let digits = !id.is_empty() && id.chars().all(|c| c.is_ascii_digit());
    if let Some(home) = linux_home(g) {
        return Ok((home.into(), format!("{} ouvert : mets {name} à jour depuis sa bibliothèque.", g.launcher_name)));
    }
    match g.store.as_str() {
        "steam" => Ok((
            "steam://open/downloads".into(),
            if g.update_pending {
                format!("Steam met {name} à jour en arrière-plan.")
            } else {
                format!("{name} est à jour.")
            },
        )),
        "gog" if digits && g.launcher_name == "GOG Galaxy" => Ok((
            format!("goggalaxy://openGameView/{id}"),
            format!("GOG Galaxy met {name} à jour en arrière-plan."),
        )),
        "epic" => Ok((
            "com.epicgames.launcher://".into(),
            format!("Epic Games met {name} à jour en arrière-plan."),
        )),
        "xbox" if cfg!(windows) => Ok((
            "ms-windows-store://downloadsandupdates".into(),
            format!("Le Microsoft Store met {name} à jour en arrière-plan."),
        )),
        "ubisoft" | "ea" | "battlenet" | "riot" | "rockstar" => {
            Err(format!("{} met {name} à jour au lancement : lance le jeu depuis Hangar.", g.launcher_name))
        }
        _ => Err(format!("{name} n'a pas de launcher : ses mises à jour se font hors de Hangar.")),
    }
}

pub fn update(g: &crate::model::Game) -> Result<String, String> {
    let (target, msg) = update_target(g)?;
    open(&target, "", None)?;
    Ok(msg)
}

/// Désinstalleur officiel d'un jeu GOG (Inno Setup), qui sait travailler sans fenêtre.
fn silent_uninstaller(g: &crate::model::Game) -> Option<String> {
    let exe = Path::new(g.install_dir.as_deref()?).join("unins000.exe");
    (g.store == "gog" && exe.is_file()).then(|| exe.to_string_lossy().into_owned())
}

/// `others` : dossiers des autres jeux connus, que la suppression ne doit jamais emporter.
pub fn uninstall(g: &crate::model::Game, others: &[std::path::PathBuf]) -> Result<String, String> {
    if cfg!(windows) {
        match g.store.as_str() {
            "steam" => return crate::manage::steam_uninstall(g, others),
            "epic" => return crate::manage::epic_uninstall(g, others),
            _ => {}
        }
    }
    if let Some(exe) = silent_uninstaller(g).filter(|_| cfg!(windows)) {
        shell_open(&exe, "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART", None, "open")?;
        return Ok(format!("Désinstallation de {} en cours…", g.name));
    }
    let (target, msg) = uninstall_target(g)?;
    open(&target, "", None)?;
    Ok(msg)
}

/// Page d'un jeu dans son launcher, d'après son identifiant portable (jeu vu chez un ami et
/// absent d'ici) : Steam, GOG Galaxy, Battle.net partout ; Microsoft Store, Epic Games, Ubisoft
/// Connect, EA app, Riot Client et Rockstar Games Launcher sous Windows. Le lien démarre le
/// launcher s'il ne tourne pas. Epic et EA n'ont pas de page par identifiant : la recherche du
/// magasin Epic (`name`), la bibliothèque de l'EA app. Rockstar s'ouvre sur son accueil.
/// None : store sans page à ouvrir, launcher absent ou identifiant douteux.
pub fn store_page(id: &str, name: &str) -> Option<Launch> {
    let (store, key) = id.split_once(':')?;
    let ok = |f: fn(char) -> bool| !key.is_empty() && key.len() <= 200 && key.chars().all(f);
    let digits = |c: char| c.is_ascii_digit();
    let target = match store {
        "steam" if ok(digits) => format!("steam://store/{key}"),
        "gog" if cfg!(target_os = "linux") && ok(digits) => crate::scanner::heroic::link("gog", key),
        "epic" if cfg!(target_os = "linux") && crate::accounts::safe_id(key, 128) => crate::scanner::heroic::link("legendary", key),
        _ if cfg!(target_os = "linux") && store != "steam" => return None,
        "gog" if ok(digits) => format!("goggalaxy://openGameView/{key}"),
        "battlenet" if ok(|c| c.is_ascii_alphanumeric()) => format!("battlenet://{key}"),
        _ if !cfg!(windows) => return None,
        "xbox" if ok(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) => {
            format!("ms-windows-store://pdp/?PFN={key}")
        }
        "epic" if !key.is_empty() => {
            let q: String = url::form_urlencoded::byte_serialize(name.trim().as_bytes()).collect();
            if q.is_empty() || q.len() > 300 {
                "com.epicgames.launcher://store".into()
            } else {
                format!("com.epicgames.launcher://store/browse?q={q}&sortBy=relevancy&sortDir=DESC")
            }
        }
        "ubisoft" if ok(digits) => format!("uplay://launch/{key}/0"),
        "ea" if !key.is_empty() => "origin2://library/open".into(),
        "riot" if ok(|c| c.is_ascii_alphanumeric() || c == '_') => {
            let client = crate::scanner::riot::client()?;
            let args = format!("--launch-product={key} --launch-patchline=live");
            return Some(Launch { kind: "exe".into(), target: client, args, cwd: None });
        }
        "rockstar" if !key.is_empty() => {
            let exe = crate::scanner::rockstar::launcher_exe()?.to_string_lossy().into_owned();
            return Some(Launch { kind: "exe".into(), target: exe, args: String::new(), cwd: None });
        }
        _ => return None,
    };
    Some(crate::model::uri(target))
}

/// Lien enregistré sur ce poste pour un protocole (`uplay`...) ; hors Windows, supposé présent.
fn protocol_known(scheme: &str) -> bool {
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_CLASSES_ROOT, RegKey};
        RegKey::predef(HKEY_CLASSES_ROOT).open_subkey(scheme).is_ok()
    }
    #[cfg(not(windows))]
    {
        let _ = scheme;
        true
    }
}

/// Launcher maison d'un jeu (celui qu'exige sa fiche Steam : Ubisoft Connect pour Rainbow Six
/// Siege...), ou d'une catégorie de la bibliothèque, ouvert sur son accueil ; Epic sur la
/// recherche du nom du jeu quand il y en a un. Steam et Battle.net partout, GOG Galaxy et Epic
/// aussi sous macOS, les autres sous Windows. None : launcher absent de ce poste ou inconnu.
pub fn launcher_home(store: &str, name: &str) -> Option<Launch> {
    let uri = |scheme: &str, target: &str| protocol_known(scheme).then(|| crate::model::uri(target));
    match store {
        "steam" => crate::scanner::steam::steam_root().map(|_| crate::model::uri("steam://open/main")),
        "epic" | "gog" if cfg!(target_os = "linux") => crate::scanner::heroic::present().then(|| crate::model::uri("heroic://")),
        _ if cfg!(target_os = "linux") => None,
        "battlenet" => uri("battlenet", "battlenet://"),
        "gog" => crate::scanner::gog::galaxy_client().map(|p| crate::model::exe(&p, "")),
        "epic" if cfg!(target_os = "macos") => {
            crate::scanner::epic::launcher_installed().then(|| crate::model::uri("com.epicgames.launcher://store"))
        }
        _ if !cfg!(windows) => None,
        "ubisoft" => uri("uplay", "uplay://"),
        "ea" => uri("origin2", "origin2://library/open"),
        "epic" if protocol_known("com.epicgames.launcher") => store_page("epic:-", name),
        "rockstar" => store_page("rockstar:-", name),
        "riot" => {
            let client = crate::scanner::riot::client()?;
            Some(Launch { kind: "exe".into(), target: client, args: String::new(), cwd: None })
        }
        "xbox" => crate::scanner::launcher_present("xbox")
            .then(|| crate::model::uri(format!("shell:AppsFolder\\{XBOX_APP}"))),
        _ => None,
    }
}

/// Page d'un jeu de la bibliothèque dans son launcher (`id` : identifiant Hangar, `steam:730`...) :
/// fiche de la bibliothèque Steam, vue du jeu dans GOG Galaxy, onglet du jeu dans Battle.net,
/// page du Microsoft Store pour un jeu Xbox. Les autres launchers n'ont pas de lien vers un jeu
/// qui ne le lance pas (Ubisoft, Riot) : ils s'ouvrent comme `launcher_home` (Epic sur la
/// recherche du nom, EA sur sa bibliothèque). None : launcher absent de ce poste ou inconnu.
pub fn game_page(store: &str, id: &str, name: &str) -> Option<Launch> {
    let key = id.split_once(':').filter(|(s, _)| *s == store).map(|(_, k)| k).unwrap_or("");
    let ok = |f: fn(char) -> bool| !key.is_empty() && key.len() <= 200 && key.chars().all(f);
    let page = match store {
        "steam" if ok(|c| c.is_ascii_digit()) => crate::scanner::steam::steam_root()
            .map(|_| crate::model::uri(format!("steam://nav/games/details/{key}"))),
        "gog" if ok(|c| c.is_ascii_digit()) => crate::scanner::gog::galaxy_client()
            .map(|_| crate::model::uri(format!("goggalaxy://openGameView/{key}"))),
        _ if cfg!(target_os = "linux") => None,
        "battlenet" if ok(|c| c.is_ascii_alphanumeric()) => {
            protocol_known("battlenet").then(|| crate::model::uri(format!("battlenet://{key}")))
        }
        "xbox" if cfg!(windows) && ok(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) => {
            Some(crate::model::uri(format!("ms-windows-store://pdp/?PFN={key}")))
        }
        _ => None,
    };
    page.or_else(|| launcher_home(store, name))
}

/// Application Xbox de Windows (identifiant d'app du paquet Microsoft.GamingApp).
const XBOX_APP: &str = "Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App";

/// Processus qui portent les fenêtres d'un launcher (noms en minuscules), pour les ramener
/// devant Hangar.
pub fn launcher_windows(store: &str) -> &'static [&'static str] {
    match store {
        "steam" => &["steamwebhelper.exe", "steam.exe", "steam_osx", "steam helper"],
        "gog" => &["galaxyclient.exe", "gog galaxy"],
        "battlenet" => &["battle.net.exe", "battle.net"],
        "xbox" => &["winstore.app.exe"],
        "epic" => &["epicgameslauncher.exe", "epicwebhelper.exe"],
        "ubisoft" => &["upc.exe", "ubisoftconnect.exe", "uplaywebcore.exe"],
        "ea" => &["eadesktop.exe"],
        "riot" => &["riot client.exe", "riotclientux.exe", "riotclientuxrender.exe", "riotclientservices.exe"],
        "rockstar" => &["launcher.exe", "launcherpatcher.exe"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_du_jeu_dans_son_launcher() {
        let page = |id: &str, name: &str| store_page(id, name).map(|l| l.target);
        assert_eq!(page("steam:620", "Portal 2").as_deref(), Some("steam://store/620"));
        if cfg!(target_os = "linux") {
            assert_eq!(page("gog:1207658924", "").as_deref(), Some("heroic://launch?appName=1207658924&runner=gog"));
            assert_eq!(page("epic:Fn", "").as_deref(), Some("heroic://launch?appName=Fn&runner=legendary"));
            assert_eq!(page("battlenet:Pro", ""), None);
        } else {
            assert_eq!(page("gog:1207658924", "").as_deref(), Some("goggalaxy://openGameView/1207658924"));
            assert_eq!(page("battlenet:Pro", "").as_deref(), Some("battlenet://Pro"));
        }
        assert_eq!(page("steam:620/../x", ""), None);
        assert_eq!(page("steam:", ""), None);
        assert_eq!(page("@celeste.exe|celeste", ""), None);
        assert_eq!(page("xbox:Bad&Name", ""), None);
        assert_eq!(page("ubisoft:1&x", ""), None);
        assert_eq!(page("inconnu:1", ""), None);
        if cfg!(windows) {
            assert_eq!(
                page("xbox:Microsoft.624F8B84B80_8wekyb3d8bbwe", "").as_deref(),
                Some("ms-windows-store://pdp/?PFN=Microsoft.624F8B84B80_8wekyb3d8bbwe")
            );
            assert_eq!(
                page("epic:Fortnite", "Hollow Knight & co").as_deref(),
                Some("com.epicgames.launcher://store/browse?q=Hollow+Knight+%26+co&sortBy=relevancy&sortDir=DESC")
            );
            assert_eq!(page("ubisoft:635", "").as_deref(), Some("uplay://launch/635/0"));
            assert_eq!(page("ea:fifa", "").as_deref(), Some("origin2://library/open"));
        } else if cfg!(target_os = "macos") {
            assert_eq!(page("epic:Fortnite", "Fortnite"), None);
        }
    }

    #[test]
    fn desinstallation_par_store() {
        use crate::model::{uri, Game};
        let s = Game::new("steam:620".into(), "Portal 2".into(), "steam", uri("steam://rungameid/620"));
        assert_eq!(uninstall_target(&s).unwrap().0, "steam://uninstall/620");
        let mut bad = s.clone();
        bad.id = "steam:620/../x".into();
        assert_ne!(uninstall_target(&bad).map(|t| t.0).unwrap_or_default(), "steam://uninstall/620/../x");
        let e = Game::new("epic:fn".into(), "Fortnite".into(), "epic", uri("x"));
        if !cfg!(target_os = "linux") {
            assert!(uninstall_target(&e).unwrap().0.starts_with("com.epicgames.launcher://"));
        }
        let h = Game::new("epic:fn".into(), "Hades".into(), "epic", uri("heroic://launch?appName=fn&runner=legendary"));
        assert_eq!(linux_uninstall(&h).unwrap().0, "heroic://");
        let d = Game::new("local:x".into(), "STK".into(), "local", uri("/usr/share/applications/stk.desktop"));
        assert!(linux_uninstall(&d).unwrap_err().contains("logithèque"));
        if cfg!(windows) {
            let u = Game::new("ubisoft:1".into(), "AC".into(), "ubisoft", uri("uplay://launch/1/0"));
            assert_eq!(uninstall_target(&u).unwrap().0, "ms-settings:appsfeatures");
        }
    }

    #[test]
    fn desinstalleur_gog_silencieux() {
        use crate::model::{uri, Game};
        let dir = tempfile::tempdir().unwrap();
        let mut g = Game::new("gog:1".into(), "Jeu".into(), "gog", uri("x"));
        g.install_dir = Some(dir.path().to_string_lossy().into_owned());
        assert!(silent_uninstaller(&g).is_none(), "pas de désinstalleur");
        std::fs::write(dir.path().join("unins000.exe"), b"").unwrap();
        assert!(silent_uninstaller(&g).unwrap().ends_with("unins000.exe"));
        g.store = "local".into();
        assert!(silent_uninstaller(&g).is_none(), "seulement GOG");
    }

    #[test]
    fn mise_a_jour_par_store() {
        use crate::model::{uri, Game};
        let mut s = Game::new("steam:620".into(), "Portal 2".into(), "steam", uri("steam://rungameid/620"));
        s.update_pending = true;
        assert_eq!(update_target(&s).unwrap().0, "steam://open/downloads");
        let mut g = Game::new("gog:1207".into(), "Witcher".into(), "gog", uri("x"));
        g.launcher_name = "GOG Galaxy".into();
        assert_eq!(update_target(&g).unwrap().0, "goggalaxy://openGameView/1207");
        g.launcher_name = "l'exécutable du jeu".into();
        assert!(update_target(&g).is_err(), "GOG sans Galaxy");
        let u = Game::new("ubisoft:1".into(), "AC".into(), "ubisoft", uri("uplay://launch/1/0"));
        assert!(update_target(&u).unwrap_err().contains("Ubisoft Connect"));
        let l = Game::new("local:x".into(), "Jeu".into(), "local", uri("x"));
        assert!(update_target(&l).unwrap_err().contains("hors de Hangar"));
    }

    #[test]
    fn messages_francais() {
        assert!(shell_error(2, "x.exe").contains("introuvable"));
        assert!(shell_error(31, "uplay://").contains("launcher"));
        assert!(shell_error(99, "x").contains("code 99"));
    }

    #[test]
    fn exe_absent() {
        let l = Launch { kind: "exe".into(), target: r"Z:\absent\jeu.exe".into(), args: String::new(), cwd: None };
        assert!(launch(&l).unwrap_err().contains("introuvable"));
    }

    #[test]
    fn chemin_app_du_store() {
        let p = r"C:\Program Files\WindowsApps\Claude_6.28899.6.0_x64__pzs8sxrjxfjjc\app\claude.exe";
        let (n, a, e, r) = package_parts(p).unwrap();
        assert_eq!((n.as_str(), a.as_str(), e.as_str(), r.as_str()), ("Claude", "x64", "pzs8sxrjxfjjc", r"app\claude.exe"));
        assert_eq!(package_parts(r"C:\Program Files\WindowsApps\Claude_6.28899.6.0_x64__pzs8sxrjxfjjc").unwrap().3, "");
        assert!(package_parts(r"D:\Jeux\Jeu\jeu.exe").is_none());
        assert!(package_parts(r"C:\Program Files\WindowsApps\Deleted\x.exe").is_none());
        assert!(current_package_path(r"Z:\absent\WindowsApps\Rien_1.0_x64__abc\x.exe").is_none());
    }}
