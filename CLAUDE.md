# Hangar - instructions pour Claude Code

Hangar est un launcher de jeux pour Windows 10/11, macOS et Linux (AppImage, visée : CachyOS) : il détecte automatiquement tous les jeux installés (Steam, Epic, GOG, Ubisoft Connect, EA app, Battle.net, Riot, Rockstar Games Launcher, Xbox / Microsoft Store, dossiers locaux, ajouts manuels), les affiche avec leurs vraies jaquettes et les lance via leur launcher, ou directement via l'exécutable quand il n'y a pas de launcher.

## Documents (à consulter, pas à lire en entier)

Ne lis pas ces docs d'office. Quand la tâche en a besoin, cherche le titre de la section utile (`rg -n '^#' docs/X.md`) et lis seulement cette section :

- `docs/SPEC.md` : ce que fait l'app, écran par écran, critères d'acceptation.
- `docs/DESIGN.md` : design system et composants. **La maquette validée par l'utilisateur fait foi.**
- `docs/ARCHITECTURE.md` : stack, modèle de données, commandes Tauri.
- `docs/RELEASES.md` : procédure de publication (début du fichier) et historique des versions. À lire seulement pour publier.
- `docs/COMPTE.md` : plan du compte Hangar facultatif (synchro, sauvegarde, temps de jeu, profil).
- `docs/ADMIN.md` : dashboard d'administration (`admin/`, `server/src/admin/`), accès par Cloudflare Access.
- `docs/ADMIN-DESIGN.md` : charte graphique du dashboard admin. **La maquette `design/reference/admin/*.dc.html` fait foi.**
- `docs/DECISIONS.md` : choix passés, à chercher par mot-clé, ajouter en fin de fichier sans le relire.
- `docs/PLAN.md` : historique de la construction initiale, à ignorer.

Maquette : `design/reference/maquette-hangar.dc.html` (70 Ko, ne jamais la lire en entier, chercher la valeur voulue avec `rg`). C'est un template de l'outil de design de Claude (`<x-dc>`, `<sc-for>`, `<sc-if>`, `{{ ... }}`), pas du code à copier : référence exacte des couleurs, tailles, espacements, keyframes, textes. Les URL `/_blob/...` ne marchent pas hors de l'outil (images : DESIGN.md, section Jaquettes).

## Économie de tokens

- Chercher avant de lire (`rg`, Grep), puis lire seulement les lignes utiles (offset/limit). Ne jamais lire les lockfiles, `site/index.html` en entier, les images de `design/` ou `docs/images/`.
- Vérifier avec `npm run verify` (sortie courte) plutôt que les commandes une par une.
- Captures d'écran seulement pour un changement visuel, et à échelle réduite.
- Pas d'agents ni de relecture de fichiers déjà lus ou juste modifiés. Réponses courtes.

## Règles non négociables

- **Langue** : toute l'interface et tous les messages sont en français. Les commentaires du code peuvent être en français.
- **Jamais de tiret cadratin** (le caractère U+2014) nulle part : code, UI, commentaires, docs, messages de commit. Utilise un tiret simple `-`. Vérifie avec `rg -n '\x{2014}' --glob '!node_modules' --glob '!target' .` (doit ne rien afficher) avant chaque commit.
- **Windows et macOS** : cibles `x86_64-pc-windows-msvc` et `universal-apple-darwin`. Tout code spécifique à Windows est sous `#[cfg(windows)]`. Le code macOS passe de préférence par `cfg!(target_os = "macos")` (compilé et testé aussi sous Windows) ; le CI (`build.yml`) compile, teste et passe clippy sur les deux systèmes. **Linux est en pause** (3 déc. 2026, voir DECISIONS.md) : plus construit ni testé, plus téléchargeable ; le site, le README et le texte des releases annoncent toujours son retour (à garder). Son code (chemin « pas Windows », `tauri.linux.conf.json`, `LinuxBlocked.svelte`) reste dans le dépôt sans être maintenu.
- **Aucune fenêtre console** ne doit s'ouvrir : chaque `Command` (PowerShell, etc.) utilise `CREATE_NO_WINDOW` (0x08000000).
- **Pas de réseau inutile** : seules les sources d'images des jeux sont appelées, depuis le backend uniquement : CDN, recherche et fiches Steam (`*.steamstatic.com`, `store.steampowered.com/api/storesearch`, `store.steampowered.com/api/appdetails` pour le genre d'un jeu et son site officiel), images Epic (`*.epicgames.com`), GOG (`api.gog.com`, `gamesdb.gog.com`, `*.gog-statics.com`), Microsoft Store (`displaycatalog.mp.microsoft.com`, `store-images.s-microsoft.com`) et SteamGridDB (`*.steamgriddb.com`, seulement si l'utilisateur a saisi sa clé). Le site officiel d'un jeu « Sur un autre PC », quand l'utilisateur clique sur « Installer » et que la fiche Steam n'en donne pas : Wikidata (`www.wikidata.org/w/api.php`, d'après le nom exact du jeu). Les comptes que l'utilisateur connecte lui-même (Paramètres > Launchers) : `api.steampowered.com`, `auth.gog.com`, `embed.gog.com` et trois services Epic (`account-public-service-prod03`, `library-service.live.use1a`, `catalog-public-service-prod06` sur `.ol.epicgames.com` / `.on.epicgames.com`), plus le compte Xbox (Windows) : `login.microsoftonline.com`, `user.auth.xboxlive.com`, `xsts.auth.xboxlive.com`, `titlehub.xboxlive.com`, `userstats.xboxlive.com` ; liste fermée dans `src-tauri/src/accounts/mod.rs`. Pour les mises à jour des jeux : `launcher-public-service-prod06.ol.epicgames.com` (versions Epic, avec le compte Epic connecté) et `content-system.gog.com` (versions publiques des jeux GOG installés), au plus toutes les 6 h. Les jeux de l'onglet Jeux web (`src/lib/web-games.json`), seulement quand l'utilisateur en lance un, dans leur propre fenêtre. Discord Rich Presence passe par l'IPC locale de l'app Discord (pas de réseau côté Hangar). Signaler un bug (bouton insecte) : `hangar-api.pamalstudio.fr/bug` (`hangar-api-test` pour Hangar Test), même sans compte, seulement quand l'utilisateur envoie un signalement ; le serveur le relaie au webhook Discord du développeur, qui n'est jamais dans l'app. Plus la mise à jour de Hangar : `latest.json` et les installeurs des releases GitHub (`github.com`, `objects.githubusercontent.com`). Pas de télémétrie. Les polices sont embarquées dans l'app (pas de Google Fonts au runtime).
- **Robustesse de la détection** : un store absent, une clé de registre manquante ou un fichier corrompu ne doivent jamais faire planter le scan. Chaque détecteur renvoie une liste vide en cas d'erreur et journalise la raison.
- **Ne jamais toucher à la Hangar installée de l'utilisateur** (`%LOCALAPPDATA%\Hangar`, ses données `studio.pamal.hangar`, ses comptes dans le coffre « Hangar »). C'est l'app qu'il télécharge et utilise : ne jamais la fermer, la relancer ni la modifier pour un test.
- **Le dépôt GitHub est public** : rien de personnel dans ce qui est commité ou poussé (chemins locaux avec le nom d'utilisateur, adresse e-mail, clés, jetons, journaux, captures avec des données privées). Vérifier le diff avant chaque push.
- **Ne jamais supprimer de fichiers de l'utilisateur.** « Masquer » cache un jeu dans Hangar, rien de plus. Seule exception : « Désinstaller », après confirmation dans Hangar, supprime le dossier du jeu connu de son launcher et ses manifestes (`src-tauri/src/manage.rs`, avec ses garde-fous).
- **Accessibilité** : vrais `<button>`, `<input>` avec `<label>`, `aria-label` sur les boutons-icônes, focus visible, navigation clavier, respect de `prefers-reduced-motion`.
- **Réseau du compte Hangar** (en plus de la liste « Pas de réseau inutile ») : le compte facultatif (Paramètres > Compte), seulement une fois l'utilisateur connecté : `hangar-api.pamalstudio.fr` (`hangar-api-test.pamalstudio.fr` pour Hangar Test), page de connexion ouverte dans son navigateur, retour par `127.0.0.1` le temps de la connexion (`src-tauri/src/cloud/`). Les amis (phase 7) passent par la même API, plus une connexion temps réel `wss://` vers `/social/live`, ouverte seulement si l'utilisateur a activé les amis (`src-tauri/src/cloud/social.rs`).
- **Réseau de Discord Rich Presence** (exception à « pas de réseau côté Hangar ») : pour un jeu sans jaquette, l'icône de son exe (PNG 256 px), ou pour un jeu dont l'utilisateur a importé sa propre jaquette, cette image réduite en PNG 256 px, est envoyée à `hangar-api.pamalstudio.fr/icons` (`hangar-api-test` pour Hangar Test), même sans compte, seulement quand Discord est ouvert, une fois par icône et par lancement de Hangar ; l'API la sert à une adresse publique que Discord télécharge (`server/src/icons.ts`).

## Commandes

```bash
npm install            # dépendances frontend + CLI Tauri
npm run dev            # lance l'app avec rechargement à chaud
npm run build          # exe + installeur NSIS dans src-tauri/target/release
npm run verify         # check + tests + cargo test + clippy + tirets cadratins, sortie courte
npm run check          # svelte-check + tsc
npm run test           # tests frontend (vitest)
cd src-tauri && cargo test && cargo clippy -- -D warnings
```

Hors de Windows, `npm run dev:web` lance le frontend seul dans un navigateur avec des données de démo (mock des commandes Tauri, voir ARCHITECTURE.md). Utilise-le pour itérer sur l'UI.

## Façon de travailler

- **Une branche par session** (plusieurs sessions travaillent en même temps) : ne jamais modifier le code dans le dossier principal sur `dev`. Au début de toute tâche qui modifie des fichiers, `node scripts/session.mjs start <nom-court>` crée la branche `session/<nom>` depuis `dev` dans son worktree `../sessions/<nom>`, puis entrer dans ce worktree (EnterWorktree avec `path`) et y travailler. `npm run verify` et `npm run test-env:install` s'y lancent comme sur `dev` (Hangar Test = dev + le travail de la session). Après la validation de l'utilisateur : commit sur la branche, `npm run session finish` (repose la branche sur `dev` et avance `dev` dessus, en local), puis sortir du worktree (ExitWorktree `keep`) et `npm run session remove <nom>` depuis le dossier principal. `dev` vers `main` : seulement quand l'utilisateur le demande, comme avant.
- À la fin de chaque changement : `npm run verify`, puis un commit avec un message clair en français.
- Après un changement visuel, compare l'UI à la maquette (`npm run dev:web` + capture). Les écarts visibles sont des bugs.
- La détection des stores est dans `src-tauri/src/scanner/` (un fichier par store) : améliore-la, ne repars pas de zéro.
- Si une information manque dans les docs, choisis l'option la plus simple qui respecte la maquette, note ton choix dans `docs/DECISIONS.md` et continue.

## Publier une version

Seulement sur demande (ou mot-clé « PUSH RELEASE ») : lis la procédure en tête de `docs/RELEASES.md` (jusqu'à « ## Historique », plus la dernière entrée pour le ton). Version toujours `patch`. **Chaque version ajoute son entrée en haut de l'historique, avant `npm version`.** Exception : un correctif sans patch note prend un 4e chiffre (1.2.27.1, `npm run correctif`), sans entrée d'historique mais avec la liste de ses corrections dans « ## Correctifs » (section « Correctif sans patch note »). Mot-clé « PUSH PATCH » : publier ce correctif d'un coup, sans redemander et sans toucher au site ni au README.
