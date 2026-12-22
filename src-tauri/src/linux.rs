//! Ce qui est propre à Linux : lancer un programme depuis l'AppImage sans lui passer nos
//! bibliothèques, lignes `Exec` des raccourcis, liens des launchers, Wine / Proton, lecture
//! rapide de `/proc` et fenêtres X11.
//! Les fonctions pures sont compilées (et testées) partout, le reste seulement sous Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Variable posée sur les jeux que Hangar lance lui-même : leurs processus (et ceux qu'ils
/// lancent à leur tour, Wine compris) se reconnaissent à elle.
pub const GAME_TAG: &str = "HANGAR_GAME";

/// Variables de l'AppImage (AppRun et greffon GTK de linuxdeploy) qui casseraient les autres
/// programmes : retirées telles quelles.
const APPIMAGE_VARS: &[&str] = &[
    "APPDIR", "APPIMAGE", "ARGV0", "OWD", "GDK_BACKEND", "GTK_THEME", "GTK_DATA_PREFIX", "GTK_EXE_PREFIX",
    "GTK_PATH", "GTK_IM_MODULE_FILE", "GDK_PIXBUF_MODULE_FILE", "GDK_PIXBUF_MODULEDIR", "GSETTINGS_SCHEMA_DIR",
    "GIO_MODULE_DIR", "GIO_EXTRA_MODULES", "WEBKIT_DISABLE_DMABUF_RENDERER", "WEBKIT_EXEC_PATH",
];

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

/// Dossier XDG donné par `var`, sinon `~/<default>`. Une valeur relative est ignorée (norme XDG).
fn xdg(var: &str, default: &str) -> PathBuf {
    std::env::var(var).map(PathBuf::from).ok().filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(default))
}

pub fn config_home() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config")
}

pub fn data_home() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share")
}

/// Nouvelle valeur d'une variable pour un programme extérieur : `None` à retirer, `Some` à garder
/// (sans les chemins de l'AppImage).
fn outside_value(key: &str, value: &str, appdir: &str) -> Option<String> {
    if APPIMAGE_VARS.contains(&key) {
        return None;
    }
    if !value.contains(appdir) {
        return Some(value.to_string());
    }
    let kept: Vec<&str> = value.split(':').filter(|p| !p.is_empty() && !p.starts_with(appdir)).collect();
    (!kept.is_empty()).then(|| kept.join(":"))
}

/// Rend à un programme extérieur l'environnement de la session : dans l'AppImage, nos
/// bibliothèques (`LD_LIBRARY_PATH`...) empêchent jeux, launchers et `xdg-open` de démarrer.
pub fn clean_env(c: &mut Command) -> &mut Command {
    let Some(appdir) = std::env::var("APPDIR").ok().filter(|d| d.len() > 1) else { return c };
    for (k, v) in std::env::vars() {
        match outside_value(&k, &v, &appdir) {
            None => {
                c.env_remove(&k);
            }
            Some(n) if n != v => {
                c.env(&k, n);
            }
            Some(_) => {}
        }
    }
    c
}

/// Programme cherché dans le `PATH` de la session (hors AppImage).
pub fn in_path(name: &str) -> Option<PathBuf> {
    let appdir = std::env::var_os("APPDIR").map(PathBuf::from);
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|d| d.is_absolute() && !appdir.as_ref().is_some_and(|a| d.starts_with(a)))
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// Une application Flatpak est-elle installée (système ou utilisateur) ?
pub fn flatpak_installed(id: &str) -> bool {
    [PathBuf::from("/var/lib/flatpak/app"), data_home().join("flatpak/app")].iter().any(|d| d.join(id).is_dir())
}

/// Découpe une ligne d'arguments : espaces, guillemets simples ou doubles, `\` pour échapper.
pub fn split_args(line: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    let mut it = line.chars();
    while let Some(c) = it.next() {
        match (quote, c) {
            (Some('\''), '\'') | (Some('"'), '"') => quote = None,
            (Some('\''), _) => cur.push(c),
            (_, '\\') => {
                cur.extend(it.next());
                started = true;
            }
            (Some(_), _) => cur.push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            (None, _) => cur.push(c),
        }
    }
    if started || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Clés de la section `[Desktop Entry]` d'un raccourci (la première valeur gagne).
pub fn desktop_entry(text: &str) -> std::collections::HashMap<&str, &str> {
    let mut kv = std::collections::HashMap::new();
    let mut inside = false;
    for l in text.lines().map(str::trim) {
        if l.starts_with('[') {
            inside = l == "[Desktop Entry]";
        } else if let Some((k, v)) = l.split_once('=').filter(|_| inside && !l.starts_with('#')) {
            kv.entry(k.trim()).or_insert(v.trim());
        }
    }
    kv
}

/// Commande d'une ligne `Exec` : échappements du format, arguments, sans les codes `%f`, `%U`...
pub fn exec_command(exec: &str) -> Vec<String> {
    // Le format échappe d'abord la chaîne (`\\` vaut `\`), puis les guillemets de la commande.
    split_args(&exec.replace("\\\\", "\\"))
        .into_iter()
        .filter_map(|a| {
            if a.len() == 2 && a.starts_with('%') && a != "%%" {
                return None;
            }
            // Marques de fichier de Flatpak (`@@ %u @@`), sans objet ici.
            if matches!(a.as_str(), "@@" | "@@u") {
                return None;
            }
            Some(a.replace("%%", "%"))
        })
        .collect()
}

/// Client d'un launcher : programme de la distribution, sinon Flatpak. (protocole, programme, Flatpak)
const CLIENTS: &[(&str, &str, &str)] = &[
    ("steam", "steam", "com.valvesoftware.Steam"),
    ("heroic", "heroic", "com.heroicgameslauncher.hgl"),
    ("lutris", "lutris", "net.lutris.Lutris"),
    ("bottles", "bottles", "com.usebottles.bottles"),
];

/// Commande qui ouvre un lien de launcher directement dans son client, sans dépendre des
/// associations du bureau. `None` : client introuvable ou protocole sans client connu.
fn client_command(uri: &str) -> Option<Vec<String>> {
    let scheme = uri.split(':').next()?;
    let (_, bin, flatpak) = CLIENTS.iter().find(|(s, _, _)| *s == scheme)?;
    // Steam des deux côtés : celui dont Hangar lit la bibliothèque.
    let prefer_flatpak = scheme == "steam"
        && crate::scanner::steam::steam_root().is_some_and(|r| r.to_string_lossy().contains("/.var/app/"));
    let native = || in_path(bin).map(|p| vec![p.to_string_lossy().into_owned()]);
    let flat = || flatpak_installed(flatpak).then(|| vec!["flatpak".to_string(), "run".into(), (*flatpak).into()]);
    let mut cmd = if prefer_flatpak { flat().or_else(native) } else { native().or_else(flat) }?;
    // Steam démarre dans la zone de notification, sauf si l'on ouvre justement une de ses pages.
    if scheme == "steam" && (uri.starts_with("steam://rungameid/") || uri.starts_with("steam://launch/")) {
        cmd.push("-silent".into());
    }
    cmd.push(uri.to_string());
    Some(cmd)
}

/// Démarre un programme détaché de Hangar et attend sa fin dans un fil : sans cela il resterait
/// en « zombie », pris pour un jeu toujours en cours.
/// `watch` : durée pendant laquelle un échec immédiat est attendu et signalé.
fn spawn(mut c: Command, watch: Duration) -> std::io::Result<Option<std::process::ExitStatus>> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Groupe à part : fermer Hangar (ou Ctrl+C dans un terminal) ne ferme pas le jeu.
        c.process_group(0);
    }
    // L'AppImage se place dans son propre dossier (en lecture seule) : jamais celui d'un jeu.
    if c.get_current_dir().is_none() {
        c.current_dir(home());
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = c.spawn()?;
    let t = Instant::now();
    while t.elapsed() < watch {
        if let Some(s) = child.try_wait()? {
            return Ok(Some(s));
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    std::thread::Builder::new().name("attente-jeu".into()).stack_size(64 * 1024).spawn(move || child.wait())?;
    Ok(None)
}

fn command(cmd: &[String]) -> Option<Command> {
    let (bin, args) = cmd.split_first()?;
    let mut c = Command::new(bin);
    c.args(args);
    clean_env(&mut c);
    Some(c)
}

/// Lien, dossier ou page web. Le client d'un launcher peut rester ouvert (Steam qui démarre) :
/// on n'attend que l'échec immédiat.
pub fn open_uri(target: &str) -> Result<(), String> {
    let direct = client_command(target);
    let is_client = direct.is_some();
    let cmd = direct.unwrap_or_else(|| vec!["xdg-open".into(), target.into()]);
    let Some(c) = command(&cmd) else { return Err("Rien à ouvrir.".into()) };
    log::info!("ouverture par {}", cmd[0]);
    match spawn(c, Duration::from_millis(1500)) {
        Ok(None) => Ok(()),
        Ok(Some(s)) if s.success() || is_client => Ok(()),
        Ok(Some(_)) => Err(no_handler(target)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err("xdg-open est introuvable : installe le paquet xdg-utils.".into())
        }
        Err(e) => Err(format!("Ouverture impossible : {e}")),
    }
}

fn no_handler(target: &str) -> String {
    let launcher = match target.split(':').next().unwrap_or_default() {
        "steam" => "Steam",
        "heroic" => "Heroic Games Launcher",
        "lutris" => "Lutris",
        "bottles" => "Bottles",
        "itch" => "itch",
        "http" | "https" => return "Aucun navigateur n'a pu s'ouvrir.".into(),
        _ => return "Aucune application n'est associée à ce lien : le launcher du jeu est-il installé ?".into(),
    };
    format!("{launcher} est introuvable : installe-le puis réessaie.")
}

/// Proton le plus récent des bibliothèques Steam (`Proton 10.0`, `Proton - Experimental`,
/// `GE-Proton...`), pour un jeu Windows quand ni umu ni Wine ne sont là.
fn proton() -> Option<(PathBuf, PathBuf)> {
    let root = crate::scanner::steam::steam_root()?;
    let mut dirs: Vec<PathBuf> = crate::scanner::steam::libraries(&root).iter().map(|l| l.join("common")).collect();
    dirs.push(root.join("compatibilitytools.d"));
    let found = dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains("Proton"))
        .map(|e| e.path().join("proton"))
        .filter(|p| p.is_file())
        .max_by_key(|p| proton_rank(&p.to_string_lossy()))?;
    Some((found, root))
}

/// Ordre des versions de Proton : numéros comparés comme des nombres (« 10.0 » après « 9.0 »).
fn proton_rank(path: &str) -> Vec<u32> {
    let name = Path::new(path).parent().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy().into_owned();
    name.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}

/// Jeu Windows : umu (Proton hors de Steam), sinon Wine, sinon le Proton de Steam.
fn windows_game(target: &str) -> Result<Command, String> {
    if let Some(umu) = in_path("umu-run") {
        let mut c = Command::new(umu);
        c.arg(target);
        return Ok(c);
    }
    if let Some(wine) = in_path("wine") {
        let mut c = Command::new(wine);
        c.arg(target);
        return Ok(c);
    }
    if let Some((proton, steam)) = proton() {
        let prefix = data_home().join("studio.pamal.hangar/proton");
        std::fs::create_dir_all(&prefix).map_err(|e| format!("Dossier de Proton impossible à créer : {e}"))?;
        let mut c = Command::new(proton);
        c.args(["run", target]).env("STEAM_COMPAT_DATA_PATH", prefix).env("STEAM_COMPAT_CLIENT_INSTALL_PATH", steam);
        return Ok(c);
    }
    Err("Ce jeu Windows a besoin de Wine ou de Proton : installe Wine, umu-launcher ou un Proton dans Steam, puis relance-le.".into())
}

/// Raccourci `.desktop` : sa commande, lue au lancement (elle a pu changer depuis le scan).
fn shortcut(target: &str) -> Result<(Command, Option<PathBuf>), String> {
    let text = std::fs::read_to_string(target).map_err(|e| format!("Raccourci illisible : {e}"))?;
    let kv = desktop_entry(&text);
    if kv.get("Terminal").is_some_and(|v| v.eq_ignore_ascii_case("true")) {
        // Un terminal doit s'ouvrir : le bureau sait lequel.
        let mut c = Command::new("gio");
        c.args(["launch", target]);
        return Ok((c, None));
    }
    let cmd = exec_command(kv.get("Exec").copied().unwrap_or_default());
    let (bin, args) = cmd.split_first().ok_or("Ce raccourci ne lance rien.")?;
    let mut c = Command::new(bin);
    c.args(args);
    Ok((c, kv.get("Path").map(PathBuf::from)))
}

/// Lance un fichier : jeu Windows, raccourci, script, AppImage ou binaire. `tag` : identifiant du
/// jeu, pour le suivre ensuite.
pub fn run_file(target: &str, args: &str, cwd: Option<&str>, tag: Option<&str>) -> Result<(), String> {
    let ext = Path::new(target).extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut dir = cwd.map(PathBuf::from);
    let mut c = match ext.as_str() {
        "exe" | "msi" | "bat" => windows_game(target)?,
        "desktop" => {
            let (c, path) = shortcut(target)?;
            dir = path;
            c
        }
        // Le bit exécutable manque souvent après une copie : bash le remplace (beaucoup de
        // scripts de jeux ne sont pas du sh pur).
        "sh" if !executable(target) => {
            let mut c = Command::new("bash");
            c.arg(target);
            c
        }
        _ => {
            make_executable(target);
            Command::new(target)
        }
    };
    c.args(split_args(args));
    if let Some(d) = dir.filter(|d| d.is_dir()) {
        c.current_dir(d);
    }
    clean_env(&mut c);
    if let Some(id) = tag {
        c.env(GAME_TAG, id);
    }
    let bin = c.get_program().to_string_lossy().into_owned();
    match spawn(c, Duration::from_millis(400)) {
        // Un lanceur qui rend la main tout de suite n'est pas un échec : le suivi le dira.
        Ok(Some(s)) if matches!(s.code(), Some(126 | 127)) => Err(format!("Impossible de lancer le jeu : {bin} ne démarre pas.")),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(format!("Impossible de lancer le jeu : {bin} est introuvable.")),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            Err("Ce fichier n'est pas autorisé à s'exécuter : coche « Exécutable » dans ses propriétés.".into())
        }
        Err(e) => Err(format!("Impossible de lancer le jeu : {e}")),
    }
}

#[cfg(unix)]
fn executable(p: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(_: &str) -> bool {
    true
}

/// Binaire ou AppImage téléchargé sans son bit exécutable : ajouté pour l'utilisateur.
#[cfg(unix)]
fn make_executable(p: &str) {
    use std::os::unix::fs::PermissionsExt;
    if let Some(m) = std::fs::metadata(p).ok().filter(|_| !executable(p)) {
        let mut perm = m.permissions();
        perm.set_mode(perm.mode() | 0o100);
        if let Err(e) = std::fs::set_permissions(p, perm) {
            log::warn!("bit exécutable : {e}");
        }
    }
}

#[cfg(not(unix))]
fn make_executable(_: &str) {}

/// Icône PNG d'un raccourci (chemin, ou nom cherché dans le thème hicolor), la plus grande.
pub fn icon_file(icon: &str, data_dirs: &[PathBuf]) -> Option<PathBuf> {
    let p = Path::new(icon);
    if p.is_absolute() {
        let ok = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("jpg"));
        return (ok && p.is_file()).then(|| p.to_path_buf());
    }
    if icon.is_empty() || icon.contains('/') {
        return None;
    }
    let file = format!("{icon}.png");
    ["512x512", "256x256", "192x192", "128x128", "96x96", "64x64", "48x48"]
        .iter()
        .flat_map(|s| data_dirs.iter().map(move |d| d.join("icons/hicolor").join(s).join("apps")))
        .chain(data_dirs.iter().map(|d| d.join("pixmaps")))
        .map(|d| d.join(&file))
        .find(|f| f.is_file())
}

/// Manettes de `/proc/bus/input/devices` (celles qui ont un `js`), par leur fichier d'événements.
pub fn pads(devices: &str) -> Vec<PathBuf> {
    devices
        .lines()
        .filter_map(|l| l.strip_prefix("H: Handlers="))
        .filter(|h| h.split_whitespace().any(|x| x.strip_prefix("js").is_some_and(|n| n.parse::<u32>().is_ok())))
        .filter_map(|h| h.split_whitespace().find(|x| x.starts_with("event")))
        .map(|e| Path::new("/dev/input").join(e))
        .collect()
}

/// Un processus de l'utilisateur, tel que le suivi des jeux en a besoin.
#[derive(Debug, Clone, Default)]
pub struct Proc {
    pub pid: u32,
    /// Nom donné par le noyau, coupé à 15 caractères.
    pub name: String,
    pub exe: Option<String>,
    pub cmd: Vec<String>,
    /// Variables d'environnement utiles (`TAGS`), sous la forme `NOM=valeur`.
    pub tags: Vec<String>,
}

/// Variables qui disent à quel jeu appartient un processus.
const TAGS: &[&str] = &[GAME_TAG, "SteamAppId", "SteamGameId", "HEROIC_APP_NAME"];

fn tags_of(environ: &[u8]) -> Vec<String> {
    environ
        .split(|b| *b == 0)
        .filter_map(|v| std::str::from_utf8(v).ok())
        .filter(|v| v.split_once('=').is_some_and(|(k, _)| TAGS.contains(&k)))
        .map(String::from)
        .collect()
}

#[cfg(target_os = "linux")]
mod sys {
    use super::{tags_of, Proc};
    use std::fs;
    use std::os::unix::fs::MetadataExt;

    /// Processus de l'utilisateur, sans les fils d'exécution, les processus du système ni les
    /// zombies : `/proc` lu directement, bien plus léger qu'une liste complète.
    pub fn procs() -> Vec<Proc> {
        let Ok(me) = fs::metadata("/proc/self").map(|m| m.uid()) else { return vec![] };
        let own = std::process::id();
        fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let pid: u32 = e.file_name().to_str()?.parse().ok()?;
                if pid == own || e.metadata().ok()?.uid() != me {
                    return None;
                }
                read(pid)
            })
            .collect()
    }

    fn read(pid: u32) -> Option<Proc> {
        let dir = format!("/proc/{pid}");
        // Vide pour un zombie.
        let cmd = fs::read(format!("{dir}/cmdline")).ok().filter(|c| !c.is_empty())?;
        let name = String::from_utf8_lossy(&fs::read(format!("{dir}/comm")).ok()?).trim_end().to_string();
        let exe = fs::read_link(format!("{dir}/exe")).ok().map(|p| p.to_string_lossy().into_owned());
        let tags = fs::read(format!("{dir}/environ")).map(|e| tags_of(&e)).unwrap_or_default();
        let cmd = cmd.split(|b| *b == 0).take(64).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
        Some(Proc { pid, name, exe, cmd, tags })
    }

    /// Met au premier plan une fenêtre de l'un de ces processus (X11 et XWayland, que KDE, GNOME
    /// et les autres écoutent). Faux : aucune fenêtre trouvée, ou session sans X11.
    pub fn focus(pids: &[u32]) -> bool {
        focus_x11(pids).unwrap_or_else(|e| {
            log::info!("fenêtre du jeu : {e}");
            false
        })
    }

    fn focus_x11(pids: &[u32]) -> Result<bool, Box<dyn std::error::Error>> {
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask};
        let (c, screen) = x11rb::connect(None)?;
        let root = c.setup().roots[screen].root;
        let atom = |n: &[u8]| -> Result<u32, Box<dyn std::error::Error>> { Ok(c.intern_atom(false, n)?.reply()?.atom) };
        let (list, pid_of, active) = (atom(b"_NET_CLIENT_LIST_STACKING")?, atom(b"_NET_WM_PID")?, atom(b"_NET_ACTIVE_WINDOW")?);
        let wins = c.get_property(false, root, list, AtomEnum::WINDOW, 0, 4096)?.reply()?;
        // De la plus haute à la plus basse.
        let wins: Vec<u32> = wins.value32().map(|v| v.collect()).unwrap_or_default();
        for w in wins.into_iter().rev() {
            let pid = c.get_property(false, w, pid_of, AtomEnum::CARDINAL, 0, 1)?.reply()?;
            let pid = pid.value32().and_then(|mut v| v.next());
            if pid.is_some_and(|p| pids.contains(&p)) {
                // Source 2 : demandé par l'utilisateur, le gestionnaire de fenêtres l'accepte.
                let ev = ClientMessageEvent::new(32, w, active, [2, 0, 0, 0, 0]);
                c.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, ev)?;
                c.flush()?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Le bureau affiche-t-il les icônes de la zone de notification ? (GNOME sans extension : non)
    pub fn has_tray() -> bool {
        let ask = || -> Result<bool, dbus::Error> {
            let c = dbus::blocking::Connection::new_session()?;
            let p = c.with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", std::time::Duration::from_secs(1));
            let (yes,): (bool,) =
                p.method_call("org.freedesktop.DBus", "NameHasOwner", ("org.kde.StatusNotifierWatcher",))?;
            Ok(yes)
        };
        ask().unwrap_or(false)
    }
}

#[cfg(target_os = "linux")]
pub use sys::{focus, has_tray, procs};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environnement_hors_appimage() {
        let d = "/tmp/.mount_HangarAb";
        assert_eq!(outside_value("LD_LIBRARY_PATH", "/tmp/.mount_HangarAb/usr/lib:/opt/x", d).as_deref(), Some("/opt/x"));
        assert_eq!(outside_value("LD_LIBRARY_PATH", "/tmp/.mount_HangarAb/usr/lib:", d), None);
        assert_eq!(outside_value("GDK_BACKEND", "x11", d), None);
        assert_eq!(outside_value("LANG", "fr_FR.UTF-8", d).as_deref(), Some("fr_FR.UTF-8"));
    }

    #[test]
    fn arguments_et_guillemets() {
        assert_eq!(split_args(r#"-a "deux mots" 'x y' z\ w "" "#), ["-a", "deux mots", "x y", "z w", ""]);
        assert!(split_args("   ").is_empty());
    }

    #[test]
    fn commande_d_un_raccourci() {
        assert_eq!(exec_command("/usr/bin/supertuxkart %U"), ["/usr/bin/supertuxkart"]);
        assert_eq!(exec_command(r#"env A=1 "/opt/Mon Jeu/jeu" --p=100%% %f"#), ["env", "A=1", "/opt/Mon Jeu/jeu", "--p=100%"]);
        assert_eq!(
            exec_command("/usr/bin/flatpak run --command=stk --file-forwarding net.stk @@u %u @@"),
            ["/usr/bin/flatpak", "run", "--command=stk", "--file-forwarding", "net.stk"]
        );
        let kv = desktop_entry("[Desktop Entry]\nExec=a\n[Desktop Action x]\nExec=b");
        assert_eq!(kv.get("Exec"), Some(&"a"));
    }

    #[test]
    fn versions_de_proton() {
        assert!(proton_rank("/s/common/Proton 10.0/proton") > proton_rank("/s/common/Proton 9.0 (Beta)/proton"));
        assert!(proton_rank("/s/c/GE-Proton10-4/proton") > proton_rank("/s/c/Proton - Experimental/proton"));
    }

    #[test]
    fn manettes_branchees() {
        let t = "N: Name=\"Clavier\"\nH: Handlers=sysrq kbd event3 leds\n\nN: Name=\"Xbox\"\nH: Handlers=event17 js0 \n";
        assert_eq!(pads(t), [Path::new("/dev/input").join("event17")]);
    }

    #[test]
    fn variables_utiles_seulement() {
        assert_eq!(tags_of(b"HOME=/h\0SteamAppId=620\0X\0"), ["SteamAppId=620"]);
    }

    #[test]
    fn icone_d_un_raccourci() {
        let t = tempfile::tempdir().unwrap();
        for s in ["48x48", "256x256"] {
            let d = t.path().join("icons/hicolor").join(s).join("apps");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("jeu.png"), b"x").unwrap();
        }
        let dirs = [t.path().to_path_buf()];
        assert!(icon_file("jeu", &dirs).unwrap().to_string_lossy().contains("256x256"));
        assert!(icon_file("absent", &dirs).is_none());
        assert!(icon_file("../x", &dirs).is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn jeu_lance_suivi_puis_disparu() {
        let t = tempfile::tempdir().unwrap();
        let sh = t.path().join("jeu.sh");
        // Sans bit exécutable, avec un argument entre guillemets.
        std::fs::write(&sh, "#!/bin/bash\n[ \"$1\" = 'a b' ] && sleep 1.2\n").unwrap();
        run_file(&sh.to_string_lossy(), "\"a b\"", None, Some("local:test-suivi")).unwrap();
        let seen = || procs().iter().any(|p| p.tags.iter().any(|t| t == "HANGAR_GAME=local:test-suivi"));
        assert!(seen(), "le jeu tourne");
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!seen(), "pas de zombie après sa fin");
    }
}
