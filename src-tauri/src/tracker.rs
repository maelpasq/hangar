//! Suivi des processus des jeux lancés : une seule boucle globale (pas un thread par jeu).
//!
//! Après un lancement, on cherche toutes les 2 s (90 s max) un processus dont l'exe est
//! dans le dossier du jeu ou dont le nom est connu. Une fois trouvé, on suit toutes les 5 s ;
//! la session se termine quand plus aucun processus du jeu n'existe. Le jeu reste ensuite
//! guetté 2 min sans bruit : s'il revient (relancé par lui-même après une mise à jour,
//! comme Lunar Client), il est de nouveau « en cours » et une nouvelle session commence.

use crate::linux::Proc;
use crate::model::{Game, Session};
use serde::Serialize;
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
#[cfg(not(target_os = "linux"))]
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tauri::{AppHandle, Emitter};

const SEARCH_EVERY: Duration = Duration::from_secs(2);
const FOLLOW_EVERY: Duration = Duration::from_secs(5);
/// Linux : le premier lancement avec Proton prépare son préfixe et ses shaders, parfois longtemps.
const SEARCH_MAX: Duration = Duration::from_secs(if cfg!(target_os = "linux") { 300 } else { 90 });
/// Après la fin d'un jeu : durée pendant laquelle on guette sa relance (mise à jour, redémarrage).
const RELAUNCH_WATCH: Duration = Duration::from_secs(120);
/// Aucun passage depuis plus longtemps : le PC était en veille, la session s'arrête là.
const SLEEP_GAP_MS: u64 = 60_000;
/// La session en cours est envoyée au frontend au moins chaque minute : fermer Hangar
/// ou éteindre le PC en pleine partie ne la perd plus.
const CHECKPOINT_MS: u64 = 60_000;

/// Processus des launchers : jamais considérés comme « le jeu ».
const LAUNCHER_PROCESSES: &[&str] = &[
    "steam.exe", "steamwebhelper.exe", "steamservice.exe", "epicgameslauncher.exe", "epicwebhelper.exe",
    "battle.net.exe", "agent.exe", "riotclientservices.exe", "riotclientux.exe", "riotclientuxrender.exe",
    "riotclientcrashhandler.exe", "galaxyclient.exe", "galaxyclient helper.exe", "galaxycommunication.exe",
    "upc.exe", "uplaywebcore.exe", "ubisoftconnect.exe", "eadesktop.exe", "eabackgroundservice.exe",
    "eaconnect_microsoft.exe", "xboxapp.exe", "gamingservices.exe", "rockstarservice.exe",
    // macOS
    "steam_osx", "steam helper", "epicgameslauncher", "epicwebhelper", "battle.net", "riotclientservices",
    "riot client", "gog galaxy",
    // Linux
    "steam", "steamwebhelper", "steam.sh", "heroic", "lutris", "bottles", "itch", "gameoverlayui",
];

/// Linux : programmes qui héritent de l'environnement d'un jeu sans être le jeu. Le serveur de
/// Wine et ses services lui survivent un moment ; un navigateur ouvert depuis le jeu reste ouvert.
const LINUX_HELPERS: &[&str] = &[
    "wineserver", "wineserver64", "services.exe", "winedevice.exe", "plugplay.exe", "svchost.exe", "rpcss.exe",
    "explorer.exe", "tabtip.exe", "conhost.exe", "xalia.exe", "firefox", "chrome", "chromium", "brave", "vivaldi-bin",
    "opera", "msedge", "zen", "librewolf", "gio", "xdg-open", "dbus-daemon", "dbus-launch", "gpg-agent",
];

/// Programmes qui en lancent un autre donné en argument : le jeu est dans leurs arguments.
const INTERPRETERS: &[&str] =
    &["sh", "bash", "python", "python3", "mono", "java", "wine", "wine64", "box64", "fex", "love", "wine-preloader", "wine64-preloader"];

pub fn is_launcher_process(name: &str) -> bool {
    let n = name.to_lowercase();
    LAUNCHER_PROCESSES.contains(&n.as_str())
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Ce qui permet de reconnaître les processus d'un jeu.
#[derive(Debug, Clone, Default)]
pub struct Spec {
    /// Dossiers (minuscules, terminés par `\`).
    dirs: Vec<String>,
    /// Noms d'exe (minuscules).
    names: Vec<String>,
    /// Exe à ignorer (minuscules) : les launchers lancés par ce jeu.
    ignore_exes: Vec<String>,
    /// Linux : variables d'environnement (`SteamAppId=620`) que portent les processus du jeu.
    tags: Vec<String>,
    /// Linux : titre du processus que Lutris garde ouvert pendant la partie.
    title: Option<String>,
}

/// Chemin comparable : minuscules, séparateurs `\` (les chemins macOS en `/` aussi).
fn norm_path(p: &str) -> String {
    p.replace('/', "\\").to_lowercase()
}

fn norm_dir(d: &str) -> Option<String> {
    let d = norm_path(d).trim_end_matches('\\').to_string();
    // Un dossier racine (« c: ») reconnaîtrait n'importe quel processus.
    (d.len() > 3).then(|| format!("{d}\\"))
}

impl Spec {
    pub fn from_game(g: &Game) -> Spec {
        let mut s = Spec::default();
        // Jeu ajouté à la main ou trouvé dans un dossier local : son exe peut être n'importe où.
        // Un dossier trop large (D:\Jeux, System32, le profil...) reconnaîtrait des processus
        // qui ne sont pas le jeu, et « Arrêter » les fermerait : on s'en tient alors au nom de
        // l'exécutable. Les dossiers donnés par les stores restent tels quels.
        let manual_exe = g.launch.kind == "exe" && matches!(g.store.as_str(), "local" | "manual");
        let narrow = |d: &str| (!(manual_exe && crate::manage::broad_dir(Path::new(d)))).then(|| norm_dir(d)).flatten();
        if let Some(d) = g.install_dir.as_deref().and_then(narrow) {
            s.dirs.push(d);
        } else if let Some(d) = manual_exe.then(|| Path::new(&g.launch.target).parent()).flatten().and_then(|p| narrow(&p.to_string_lossy())) {
            s.dirs.push(d);
        }
        s.names = g.process_names.iter().map(|n| n.to_lowercase()).collect();
        if s.dirs.is_empty() && s.names.is_empty() && manual_exe {
            let exe = Path::new(&g.launch.target).file_name().map(|n| n.to_string_lossy().to_lowercase());
            s.names.extend(exe.filter(|n| n.ends_with(".exe")));
        }
        if g.launch.kind == "exe" && matches!(g.store.as_str(), "riot" | "gog" | "battlenet" | "rockstar") {
            s.ignore_exes.push(norm_path(&g.launch.target));
        }
        if cfg!(target_os = "linux") {
            s.tags.push(format!("{}={}", crate::linux::GAME_TAG, g.id));
            if let Some(id) = g.steam_app_id.filter(|_| g.store == "steam") {
                s.tags.extend([format!("SteamAppId={id}"), format!("SteamGameId={id}")]);
            }
            let link = url::Url::parse(&g.launch.target).ok().filter(|u| u.scheme() == "heroic");
            let app = link.and_then(|u| u.query_pairs().find(|(k, _)| k == "appName").map(|(_, v)| v.into_owned()));
            s.tags.extend(app.map(|a| format!("HEROIC_APP_NAME={a}")));
            s.title = g.launch.target.starts_with("lutris:").then(|| format!("lutris-wrapper: {}", g.name));
        }
        s
    }

    /// Vrai si le processus (nom, chemin de l'exe) appartient au jeu.
    pub fn matches(&self, name: &str, exe: Option<&str>) -> bool {
        let name = name.to_lowercase();
        if is_launcher_process(&name) {
            return false;
        }
        let exe = exe.map(norm_path);
        if let Some(e) = &exe {
            if self.ignore_exes.iter().any(|x| x == e) {
                return false;
            }
            if self.dirs.iter().any(|d| e.starts_with(d.as_str())) {
                return true;
            }
        }
        self.names.contains(&name)
    }

    /// Comme `matches`, avec ce que Linux dit en plus : variables du jeu, ligne de commande (sous
    /// Wine ou Proton, l'exe du processus est celui de Wine), nom coupé à 15 caractères.
    pub fn owns(&self, p: &Proc) -> bool {
        if !cfg!(target_os = "linux") {
            return self.matches(&p.name, p.exe.as_deref());
        }
        let name = p.name.to_lowercase();
        if LINUX_HELPERS.contains(&name.as_str()) || is_launcher_process(&name) {
            return false;
        }
        if self.tags.iter().any(|t| p.tags.contains(t)) || self.matches(&p.name, p.exe.as_deref()) {
            return true;
        }
        let Some(first) = p.cmd.first() else { return false };
        if let Some(t) = &self.title {
            // Sans le module setproctitle : « python3 .../lutris-wrapper <nom> ... ».
            let name = t.trim_start_matches("lutris-wrapper: ");
            if first == t || p.cmd.windows(2).take(2).any(|w| w[0].ends_with("/lutris-wrapper") && w[1] == name) {
                return true;
            }
        }
        // « Z:\\home\\...\\Jeu.exe » sous Wine, chemin Unix sinon.
        let path = |a: &str| {
            let a = norm_path(a);
            a.strip_prefix("z:").map(String::from).unwrap_or(a)
        };
        let base = |a: &str| a.rsplit(['/', '\\']).next().unwrap_or_default().to_lowercase();
        let bin = base(first);
        // Nom coupé par le noyau : la ligne de commande donne le nom entier.
        if self.names.contains(&bin) || (name.len() >= 15 && self.names.iter().any(|n| n.starts_with(&name))) {
            return true;
        }
        let args = if INTERPRETERS.contains(&bin.as_str()) { p.cmd.len() } else { 1 };
        p.cmd.iter().take(args).any(|a| self.dirs.iter().any(|d| path(a).starts_with(d.as_str())))
    }
}

enum Phase {
    Searching { since: Instant },
    Running { start: u64, last_seen: u64, saved: u64, pids: Vec<u32> },
}

struct Entry {
    game_id: String,
    spec: Spec,
    phase: Phase,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct RunningEvent {
    game_id: String,
    pid: u32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct EndedEvent {
    game_id: String,
    session: Option<Session>,
}

/// Point d'étape d'une session (le jeu tourne encore) : le frontend l'enregistre et la
/// remplace par la suite (même jeu, même début).
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SessionEvent {
    game_id: String,
    session: Session,
}

/// Passage de suivi d'un jeu qui tourne encore : renvoie la session à enregistrer, s'il y en a une.
fn follow(game_id: &str, start: &mut u64, last_seen: &mut u64, saved: &mut u64, now: u64) -> Option<Session> {
    let out = if now.saturating_sub(*last_seen) > SLEEP_GAP_MS {
        // Veille : la session s'arrête au dernier passage, une nouvelle commence au réveil.
        let s = Session { game_id: game_id.to_string(), start: *start, end: *last_seen };
        *start = now;
        *saved = now;
        Some(s)
    } else if now.saturating_sub(*saved) >= CHECKPOINT_MS {
        *saved = now;
        Some(Session { game_id: game_id.to_string(), start: *start, end: now })
    } else {
        None
    };
    *last_seen = now;
    out
}

pub struct Tracker {
    entries: Arc<Mutex<Vec<Entry>>>,
    wake: Mutex<Sender<()>>,
}

/// Linux : `/proc` lu directement, sans rien garder en mémoire entre deux passages.
#[cfg(target_os = "linux")]
#[derive(Default)]
struct System;

#[cfg(target_os = "linux")]
impl System {
    fn new() -> Self {
        System
    }
}

#[cfg(target_os = "linux")]
fn refresh(_: &mut System) -> Vec<Proc> {
    crate::linux::procs()
}

#[cfg(not(target_os = "linux"))]
fn refresh(sys: &mut System) -> Vec<Proc> {
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    sys.processes()
        .iter()
        .map(|(pid, p)| Proc {
            pid: pid.as_u32(),
            name: p.name().to_string_lossy().into_owned(),
            exe: p.exe().map(|e| e.to_string_lossy().into_owned()),
            ..Default::default()
        })
        .collect()
}

impl Tracker {
    /// Démarre la boucle de suivi globale.
    pub fn start(app: AppHandle) -> Tracker {
        let (tx, rx) = mpsc::channel::<()>();
        let entries: Arc<Mutex<Vec<Entry>>> = Arc::default();
        let shared = entries.clone();
        std::thread::Builder::new()
            .name("hangar-tracker".into())
            .spawn(move || {
                let mut sys = System::new();
                // Jeux tout juste terminés, guettés le temps d'une relance (phase Searching,
                // `since` = la fin). Hors de la liste partagée : ni « en cours » ni arrêtables.
                let mut watching: Vec<Entry> = vec![];
                loop {
                    let wait = {
                        let e = shared.lock().unwrap_or_else(|p| p.into_inner());
                        if !watching.is_empty() {
                            Some(SEARCH_EVERY)
                        } else if e.is_empty() {
                            None
                        } else if e.iter().any(|x| matches!(x.phase, Phase::Searching { .. })) {
                            Some(SEARCH_EVERY)
                        } else {
                            Some(FOLLOW_EVERY)
                        }
                    };
                    match wait {
                        None => {
                            if rx.recv().is_err() {
                                return;
                            }
                        }
                        Some(d) => match rx.recv_timeout(d) {
                            Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                            Err(RecvTimeoutError::Disconnected) => return,
                        },
                    }
                    let procs = refresh(&mut sys);
                    let now = now_ms();
                    let mut running = vec![];
                    let mut ended = vec![];
                    let mut steps = vec![];
                    let mut gone = vec![];
                    {
                        let mut list = shared.lock().unwrap_or_else(|p| p.into_inner());
                        list.retain_mut(|e| {
                            let pids: Vec<u32> = procs
                                .iter()
                                .filter(|p| e.spec.owns(p))
                                .map(|p| p.pid)
                                .collect();
                            match &mut e.phase {
                                Phase::Searching { since } => {
                                    if let Some(&pid) = pids.first() {
                                        running.push(RunningEvent { game_id: e.game_id.clone(), pid });
                                        e.phase = Phase::Running { start: now, last_seen: now, saved: now, pids };
                                        true
                                    } else if since.elapsed() > SEARCH_MAX {
                                        log::info!("suivi : {} jamais détecté, abandon", e.game_id);
                                        ended.push(EndedEvent { game_id: e.game_id.clone(), session: None });
                                        false
                                    } else {
                                        true
                                    }
                                }
                                Phase::Running { start, last_seen, saved, pids: old } => {
                                    if pids.is_empty() {
                                        let session =
                                            Session { game_id: e.game_id.clone(), start: *start, end: *last_seen };
                                        ended.push(EndedEvent { game_id: e.game_id.clone(), session: Some(session) });
                                        gone.push(e.game_id.clone());
                                        e.phase = Phase::Searching { since: Instant::now() };
                                        true
                                    } else {
                                        if let Some(session) = follow(&e.game_id, start, last_seen, saved, now) {
                                            steps.push(SessionEvent { game_id: e.game_id.clone(), session });
                                        }
                                        *old = pids;
                                        true
                                    }
                                }
                            }
                        });
                        // Les jeux terminés passent dans le guet.
                        let mut i = 0;
                        while i < list.len() {
                            if gone.contains(&list[i].game_id) {
                                watching.push(list.remove(i));
                            } else {
                                i += 1;
                            }
                        }
                        // Relancé depuis Hangar entre-temps : le suivi normal a repris la main.
                        watching.retain(|w| !list.iter().any(|e| e.game_id == w.game_id));
                        let mut i = 0;
                        while i < watching.len() {
                            let w = &watching[i];
                            let pids: Vec<u32> = procs
                                .iter()
                                .filter(|p| w.spec.owns(p))
                                .map(|p| p.pid)
                                .collect();
                            let expired = matches!(w.phase, Phase::Searching { since } if since.elapsed() > RELAUNCH_WATCH);
                            if let Some(&pid) = pids.first() {
                                let mut w = watching.remove(i);
                                log::info!("suivi : {} relancé tout seul (mise à jour ?)", w.game_id);
                                running.push(RunningEvent { game_id: w.game_id.clone(), pid });
                                w.phase = Phase::Running { start: now, last_seen: now, saved: now, pids };
                                list.push(w);
                            } else if expired {
                                watching.remove(i);
                            } else {
                                i += 1;
                            }
                        }
                    }
                    if !running.is_empty() {
                        crate::veil::settle();
                    }
                    if ended.iter().any(|e| e.session.is_none()) {
                        // Jeu jamais détecté : son launcher attend peut-être l'utilisateur.
                        crate::veil::lift();
                    }
                    for r in running {
                        log::info!("suivi : {} en cours (pid {})", r.game_id, r.pid);
                        let _ = app.emit("launch://running", r);
                    }
                    for s in steps {
                        let _ = app.emit("launch://session", s);
                    }
                    for e in ended {
                        log::info!("suivi : {} terminé", e.game_id);
                        let _ = app.emit("launch://ended", e);
                    }
                }
            })
            .expect("thread de suivi");
        Tracker { entries, wake: Mutex::new(tx) }
    }

    /// Commence à chercher les processus d'un jeu qui vient d'être lancé.
    pub fn track(&self, g: &Game) {
        {
            let mut list = self.entries.lock().unwrap_or_else(|p| p.into_inner());
            if list.iter().any(|e| e.game_id == g.id) {
                return; // déjà suivi (relancé pendant qu'il tourne)
            }
            list.push(Entry {
                game_id: g.id.clone(),
                spec: Spec::from_game(g),
                phase: Phase::Searching { since: Instant::now() },
            });
        }
        let _ = self.wake.lock().unwrap_or_else(|p| p.into_inner()).send(());
    }

    /// Vrai si le jeu est lancé ou en cours de démarrage.
    pub fn is_tracked(&self, game_id: &str) -> bool {
        self.entries.lock().unwrap_or_else(|p| p.into_inner()).iter().any(|e| e.game_id == game_id)
    }

    /// Ramène la fenêtre du jeu en cours au premier plan. Faux si elle est introuvable.
    pub fn focus(&self, game_id: &str) -> Result<bool, String> {
        let pids = {
            let list = self.entries.lock().unwrap_or_else(|p| p.into_inner());
            let e = list.iter().find(|e| e.game_id == game_id).ok_or("Ce jeu n'est pas en cours.")?;
            match &e.phase {
                Phase::Running { pids, .. } => pids.clone(),
                Phase::Searching { .. } => return Err("Le jeu n'a pas encore démarré.".into()),
            }
        };
        #[cfg(target_os = "linux")]
        return Ok(crate::linux::focus(&pids));
        #[cfg(not(target_os = "linux"))]
        Ok(crate::veil::bring_front(&pids))
    }

    /// Termine proprement le jeu : demande de fermeture, puis arrêt forcé après 4 s.
    pub fn stop(&self, game_id: &str) -> Result<(), String> {
        let (pids, spec) = {
            let list = self.entries.lock().unwrap_or_else(|p| p.into_inner());
            let e = list.iter().find(|e| e.game_id == game_id).ok_or("Ce jeu n'est pas en cours.")?;
            match &e.phase {
                Phase::Running { pids, .. } => (pids.clone(), e.spec.clone()),
                Phase::Searching { .. } => return Err("Le jeu n'a pas encore démarré.".into()),
            }
        };
        std::thread::spawn(move || {
            for pid in &pids {
                request_close(*pid);
            }
            std::thread::sleep(Duration::from_secs(4));
            // Linux : aussi les processus apparus entre-temps ; la lecture neuve écarte un pid réutilisé.
            #[cfg(target_os = "linux")]
            for p in crate::linux::procs().iter().filter(|p| spec.owns(p)) {
                log::info!("arrêt forcé du pid {}", p.pid);
                signal(p.pid, "-KILL");
            }
            #[cfg(not(target_os = "linux"))]
            force_stop(pids, &spec);
        });
        Ok(())
    }
}

/// Arrête les processus du jeu qui n'ont pas répondu à la demande de fermeture.
#[cfg(not(target_os = "linux"))]
fn force_stop(pids: Vec<u32>, spec: &Spec) {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    for pid in pids {
        if let Some(p) = sys.process(Pid::from_u32(pid)) {
            // Vérifie que le pid n'a pas été réutilisé par un autre programme.
            let exe = p.exe().map(|e| e.to_string_lossy().into_owned());
            if spec.matches(&p.name().to_string_lossy(), exe.as_deref()) {
                log::info!("arrêt forcé du pid {pid}");
                p.kill();
            }
        }
    }
}

/// Demande la fermeture d'un processus (taskkill sans /F, sans fenêtre console).
#[cfg(windows)]
fn request_close(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new(crate::launcher::windows_tool("System32/taskkill.exe"))
        .args(["/PID", &pid.to_string()])
        .creation_flags(crate::launcher::CREATE_NO_WINDOW)
        .output();
}

/// Demande la fermeture d'un processus (SIGTERM, le jeu peut sauvegarder).
#[cfg(not(windows))]
fn request_close(pid: u32) {
    signal(pid, "-TERM");
}

#[cfg(not(windows))]
fn signal(pid: u32, sig: &str) {
    let _ = std::process::Command::new("/bin/kill").args([sig, &pid.to_string()]).output();
}

#[cfg(test)]
mod tests {
    #[test]
    fn veille_et_points_d_etape() {
        let (mut start, mut seen, mut saved) = (0u64, 0u64, 0u64);
        // Passages normaux : un point d'étape par minute.
        assert!(follow("g", &mut start, &mut seen, &mut saved, 5_000).is_none());
        let s = follow("g", &mut start, &mut seen, &mut saved, 60_000).unwrap();
        assert_eq!((s.start, s.end), (0, 60_000));
        assert!(follow("g", &mut start, &mut seen, &mut saved, 65_000).is_none());
        // Réveil après 8 h de veille : la session s'arrête au dernier passage.
        let wake = 65_000 + 8 * 3_600_000;
        let s = follow("g", &mut start, &mut seen, &mut saved, wake).unwrap();
        assert_eq!((s.start, s.end), (0, 65_000));
        assert_eq!((start, seen), (wake, wake));
        let s = follow("g", &mut start, &mut seen, &mut saved, wake + 60_000).unwrap();
        assert_eq!((s.start, s.end), (wake, wake + 60_000));
    }

    use super::*;
    use crate::model::{uri, Launch};

    #[test]
    fn reconnait_par_dossier_et_par_nom() {
        let mut g = Game::new("steam:1".into(), "Jeu".into(), "steam", uri("steam://rungameid/1"));
        g.install_dir = Some(r"C:\Steam\steamapps\common\Jeu".into());
        g.process_names = vec!["JeuLauncher.exe".into()];
        let s = Spec::from_game(&g);
        assert!(s.matches("Jeu-Win64-Shipping.exe", Some(r"c:\steam\steamapps\COMMON\jeu\bin\Jeu-Win64-Shipping.exe")));
        assert!(!s.matches("Jeu2.exe", Some(r"C:\Steam\steamapps\common\Jeu2\Jeu2.exe")));
        assert!(s.matches("jeulauncher.exe", None));
        assert!(!s.matches("steam.exe", Some(r"C:\Steam\steamapps\common\Jeu\steam.exe")));
    }

    #[test]
    fn ignore_le_launcher_du_store() {
        let mut g = Game::new(
            "riot:valorant".into(),
            "VALORANT".into(),
            "riot",
            Launch { kind: "exe".into(), target: r"C:\Riot Games\Riot Client\RiotClientServices.exe".into(), args: String::new(), cwd: None },
        );
        g.install_dir = Some(r"C:\Riot Games".into());
        let s = Spec::from_game(&g);
        assert!(!s.matches("RiotClientServices.exe", Some(r"C:\Riot Games\Riot Client\RiotClientServices.exe")));
        assert!(s.matches("VALORANT.exe", Some(r"C:\Riot Games\VALORANT\live\VALORANT.exe")));
    }

    #[test]
    #[cfg(windows)] // chemin Windows : sous macOS `D:\...` n'a pas de dossier parent
    fn jeu_manuel_sans_dossier_et_racine_refusee() {
        let g = Game::new("manual:x".into(), "X".into(), "manual", crate::model::exe(Path::new(r"D:\Jeux\X\x.exe"), ""));
        let s = Spec::from_game(&g);
        assert!(s.matches("x.exe", Some(r"D:\Jeux\X\x.exe")));
        let mut r = Game::new("local:c".into(), "C".into(), "local", uri("x"));
        r.install_dir = Some(r"C:\".into());
        assert!(!Spec::from_game(&r).matches("explorer.exe", Some(r"C:\Windows\explorer.exe")));
        // Exe rangé dans un dossier partagé ou système : seul ce nom d'exe est suivi.
        for exe in [r"D:\Jeux\jeu.exe", r"C:\Windows\System32\mspaint.exe"] {
            let g = Game::new("manual:y".into(), "Y".into(), "manual", crate::model::exe(Path::new(exe), ""));
            let s = Spec::from_game(&g);
            let name = Path::new(exe).file_name().unwrap().to_string_lossy().into_owned();
            assert!(s.matches(&name, Some(exe)), "{exe}");
            let voisin = Path::new(exe).with_file_name("autre.exe").to_string_lossy().into_owned();
            assert!(!s.matches("autre.exe", Some(&voisin)), "{exe} : un autre programme du même dossier");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn processus_d_un_jeu_sous_linux() {
        use crate::model::{exe, uri};
        let p = |name: &str, exe: &str, cmd: &[&str], tags: &[&str]| Proc {
            pid: 1,
            name: name.into(),
            exe: Some(exe.into()),
            cmd: cmd.iter().map(|c| c.to_string()).collect(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
        };
        let mut steam = Game::new("steam:620".into(), "Portal 2".into(), "steam", uri("steam://rungameid/620"));
        steam.steam_app_id = Some(620);
        steam.install_dir = Some("/home/u/.local/share/Steam/steamapps/common/Portal 2".into());
        let s = Spec::from_game(&steam);
        let wine = "/home/u/.local/share/Steam/steamapps/common/Proton/files/bin/wine64-preloader";
        assert!(s.owns(&p("portal2.exe", wine, &[r"Z:\home\u\.local\share\Steam\steamapps\common\Portal 2\portal2.exe"], &[])), "Proton");
        assert!(s.owns(&p("reaper", "/x/reaper", &["reaper", "SteamLaunch", "AppId=620"], &["SteamAppId=620"])));
        assert!(!s.owns(&p("wineserver", "/x/wineserver", &["wineserver"], &["SteamAppId=620"])), "survit au jeu");
        assert!(!s.owns(&p("firefox", "/usr/lib/firefox", &["firefox"], &["SteamAppId=620"])), "ouvert depuis le jeu");
        assert!(!s.owns(&p("jeu", "/x/jeu", &["jeu"], &["SteamAppId=6200"])));
        assert!(!s.owns(&p("vim", "/usr/bin/vim", &["vim", "/home/u/.local/share/Steam/steamapps/common/Portal 2/a.txt"], &[])));

        let heroic = Game::new("epic:Min".into(), "Hades".into(), "epic", uri("heroic://launch?appName=Min&runner=legendary"));
        assert!(Spec::from_game(&heroic).owns(&p("Hades.exe", wine, &["Hades.exe"], &["HEROIC_APP_NAME=Min"])));
        let lutris = Game::new("local:lutris-ow".into(), "Overwatch".into(), "local", uri("lutris:rungameid/2"));
        assert!(Spec::from_game(&lutris).owns(&p("python3", "/usr/bin/python3", &["lutris-wrapper: Overwatch"], &[])));

        let mut local = Game::new("local:a".into(), "Nom Tres Long".into(), "local", exe(Path::new("/opt/x/y.desktop"), ""));
        local.process_names = vec!["un-nom-de-jeu-tres-long".into()];
        assert!(Spec::from_game(&local).owns(&p("un-nom-de-jeu-t", "/usr/bin/z", &["z"], &[])), "nom coupé par le noyau");
    }
}
