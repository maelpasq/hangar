<script lang="ts">
  // Paramètres : une navigation par section à gauche, une section à la fois à droite.
  // Chaque section est une suite de groupes (carte) faits de lignes « libellé + aide | réglage ».
  import { addFolder, removeFolder, removeManualGame } from '../actions';
  import { contextMenu, copyText } from '../menus';
  import { api } from '../api';
  import { art } from '../art.svelte';
  import Icon, { type IconName } from '../components/Icon.svelte';
  import Dropdown from '../components/Dropdown.svelte';
  import PadTips from '../components/PadTips.svelte';
  import { padFromAnywhere, padNote } from '../pad-tips';
  import Segmented from '../components/Segmented.svelte';
  import SteamGridSetup from '../components/SteamGridSetup.svelte';
  import StoreLogo from '../components/StoreLogo.svelte';
  import Toggle from '../components/Toggle.svelte';
  import UserName from '../components/UserName.svelte';
  import { ACCENTS, STORE_ORDER, STORES } from '../stores-meta';
  import { accounts } from '../stores/accounts.svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { MAX_FEATURED, VISIBILITY, prettyCode, social } from '../stores/social.svelte';
  import { acceptImage, type CropShape } from '../util/avatar';
  import { library } from '../stores/library.svelte';
  import { ui } from '../stores/ui.svelte';
  import { updater } from '../stores/update.svelte';
  import { runner } from '../stores/runner.svelte';
  import { startPages } from '../start-page';
  import type { AccountStatus, CloseAction, Prefs, StartPage, StoreId, Theme } from '../types';
  import { MAX_PROFILE_GAMES } from '../util/sync';
  import { hoursLabel, plural, relativeDay } from '../util/format';
  import { isLinux, isMac } from '../util/platform';
  import { RELEASES, notesBetween, notesVersion } from '../util/release-notes';
  import { suspensionText } from '../util/suspension';

  type SectionId = 'account' | 'friends' | 'general' | 'appearance' | 'pad' | 'launchers' | 'library' | 'covers';

  const os = isMac ? 'macOS' : isLinux ? 'Linux' : 'Windows';

  let section = $state<SectionId>('general');
  // Section demandée d'ailleurs (clic sur le compte dans la barre latérale).
  $effect(() => {
    const want = ui.settingsSection;
    if (want) {
      go(want as SectionId);
      ui.settingsSection = null;
    }
  });
  // Amis : catégorie réservée au compte connecté (déconnexion pendant qu'elle est ouverte).
  $effect(() => {
    if (section === 'friends' && !cloud.status.connected) section = 'account';
  });
  void cloud.refresh();

  // Compte Hangar : renommer ce poste.
  let renaming = $state<string | null>(null);
  let newName = $state('');
  async function saveName(e: SubmitEvent) {
    e.preventDefault();
    if (renaming && newName.trim() && (await cloud.renameDevice(renaming, newName))) renaming = null;
  }

  // Compte Hangar : profil (pseudo, avatar, visibilité).
  let editingPseudo = $state(false);
  let pseudo = $state('');
  let profileBusy = $state(false);
  let avatarInput = $state<HTMLInputElement>();
  async function profileTask(task: () => Promise<boolean>): Promise<boolean> {
    profileBusy = true;
    try {
      return await task();
    } finally {
      profileBusy = false;
    }
  }
  async function savePseudo(e: SubmitEvent) {
    e.preventDefault();
    if (pseudo.trim().length >= 2 && (await profileTask(() => cloud.setName(pseudo)))) editingPseudo = false;
  }
  /** Ouvre l'image choisie dans la fenêtre de recadrage, qui l'envoie une fois validée. */
  function pickImage(e: Event, shape: CropShape) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    if (!acceptImage(file)) {
      ui.toast('Image illisible ou trop lourde : choisis un PNG, un JPEG ou un WebP de moins de 20 Mo.', { error: true });
      return;
    }
    const save = (bytes: Uint8Array) =>
      profileTask(() => (shape === 'avatar' ? cloud.setAvatar(bytes) : social.setBanner(bytes)));
    ui.modal = { kind: 'crop', file, shape, save };
  }
  // Amis et confidentialité (docs/COMPTE.md, phase 7).
  let bannerInput = $state<HTMLInputElement>();
  const PRIVACY: { key: 'status' | 'game' | 'play' | 'library'; label: string; hint: string }[] = [
    { key: 'status', label: 'Statut en ligne', hint: 'En ligne ou hors ligne.' },
    { key: 'game', label: 'Jeu en cours', hint: 'Le jeu auquel tu joues, et les jeux que tu lances.' },
    { key: 'play', label: 'Temps de jeu', hint: 'Ton temps total et tes jeux les plus joués.' },
    { key: 'library', label: 'Bibliothèque', hint: 'Tes jeux favoris, collections mises en avant, jeux en commun et nouveaux jeux.' }
  ];
  function toggleFeatured(id: string) {
    const cur = library.state.prefs.showcase;
    library.state.prefs.showcase = cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id].slice(-MAX_FEATURED);
    library.save();
  }
  // Jeux favoris du profil (choisis dans la fenêtre « Jeux favoris »).
  const favs = $derived(library.state.prefs.profileGames);
  function removeFav(id: string) {
    library.state.prefs.profileGames = favs.filter((g) => g.id !== id);
    library.save();
  }
  async function copyFriendCode() {
    if (!social.settings) return;
    try {
      await navigator.clipboard.writeText(prettyCode(social.settings.code));
      ui.toast('Code ami copié.');
    } catch {
      ui.toast('Copie impossible.', { error: true });
    }
  }

  let version = $state('');
  api.appVersion().then(
    (v) => (version = v),
    () => {}
  );
  void accounts.refresh();

  const connectedCount = $derived(accounts.list.filter((a) => a.connected).length);
  const hidden = $derived([
    ...library.all.filter((g) => library.state.hidden.includes(g.id)),
    // Jeux du compte masqués sur ce PC seulement.
    ...library.ghosts.filter((g) => library.state.cloud.hiddenHere.includes(g.id) && !library.state.hidden.includes(g.id))
  ]);
  const syncHint = $derived(
    cloud.syncState === 'syncing'
      ? 'Synchronisation en cours...'
      : cloud.syncState === 'offline'
        ? 'Hors ligne : tes changements partiront au retour du réseau.'
        : cloud.syncState === 'error'
          ? 'Le serveur du compte a refusé, nouvel essai dans quelques minutes.'
          : cloud.lastSync
            ? `À jour (${new Date(cloud.lastSync).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })})`
            : 'À jour'
  );
  // Les launchers où l'on peut relier un compte en premier, puis l'ordre habituel (tri stable).
  const stores = $derived(
    STORE_ORDER.filter((s) => s !== 'manual' || (library.countsAll.manual ?? 0) > 0).sort(
      (a, b) => Number(!!accounts.byStore.get(b)?.connectable) - Number(!!accounts.byStore.get(a)?.connectable),
    ),
  );

  const sections = $derived<{ id: SectionId; label: string; title?: string; icon: IconName; badge?: number; alert?: boolean }[]>([
    { id: 'general', label: 'Général', icon: 'sliders' },
    { id: 'account', label: 'Compte et profil', icon: 'user' },
    // Amis : seulement avec un compte connecté.
    ...(cloud.status.connected ? [{ id: 'friends' as const, label: 'Amis et confidentialité', icon: 'users' as const }] : []),
    { id: 'appearance', label: 'Apparence', icon: 'sun' },
    { id: 'pad', label: 'Mode manette', icon: 'gamepad' },
    {
      id: 'launchers',
      label: 'Launchers',
      title: 'Launchers et comptes',
      icon: 'grid',
      badge: connectedCount || undefined
    },
    { id: 'library', label: 'Bibliothèque', icon: 'folder' },
    { id: 'covers', label: 'Jaquettes', icon: 'image', alert: !library.state.prefs.steamGridDb }
  ]);
  const current = $derived(sections.find((s) => s.id === section) ?? sections[0]);

  const intro = $derived<Record<SectionId, string>>({
    account: cloud.status.connected
      ? 'Ton compte, ton profil et tes postes reliés.'
      : 'Facultatif. Hangar reste complet sans compte.',
    friends: 'Tes amis, et ce que les autres voient de toi.',
    general: 'Comportement de Hangar et mises à jour.',
    appearance: "Thème et couleur de l'interface.",
    pad: 'Hangar en plein écran, à la manette ou au clavier.',
    launchers:
      'Les launchers où Hangar cherche tes jeux. Relie un compte pour retrouver aussi ceux qui ne sont pas sur cet appareil.',
    library: 'Dossiers de jeux, ajouts à la main et jeux masqués.',
    covers: 'Où Hangar trouve les jaquettes et les bannières.'
  });

  function go(id: SectionId) {
    section = id;
    document.querySelector('.settings-page')?.scrollTo({ top: 0 });
  }

  // ─── Réglages simples ───

  type BoolPref = Exclude<keyof Prefs, 'steamGridDb' | 'webGames' | 'startPage' | 'closeAction' | 'showcase' | 'profileGames'>;

  async function setPref(key: BoolPref, on: boolean) {
    const prefs = library.state.prefs;
    const before = { startWithWindows: prefs.startWithWindows, padAtLogin: prefs.padAtLogin };
    // Mode manette au démarrage : Hangar doit aussi démarrer avec le système (et sans lui, plus de mode manette au démarrage).
    const autostart = key === 'startWithWindows' || (key === 'padAtLogin' && on && !prefs.startWithWindows);
    prefs[key] = on;
    if (key === 'padAtLogin' && on) prefs.startWithWindows = true;
    if (key === 'startWithWindows' && !on) prefs.padAtLogin = false;
    library.save();
    if (autostart) {
      try {
        await api.setAutostart(on);
      } catch (e) {
        Object.assign(prefs, before);
        library.save();
        ui.toast(`Impossible de modifier le démarrage automatique : ${String(e)}`, { error: true });
      }
    }
    if (key === 'autoCovers') art.reset();
    // Mode manette activé : ce qu'il faut désactiver pour que le bouton n'ouvre que Hangar.
    if (key === 'padButton' && on) ui.modal = { kind: 'padSetup' };
    // Discord : la présence en cours s'affiche ou s'efface tout de suite.
    if (key === 'discordPresence') {
      if (on) runner.syncPresence();
      else api.setPresence(null, 0).catch(() => {});
    }
  }

  const startOptions = $derived(startPages(library.state.prefs.webGames === true));
  const startPage = $derived<StartPage>(
    startOptions.find((o) => o.value === library.state.prefs.startPage)?.value ?? 'home'
  );

  function setStartPage(p: StartPage) {
    library.state.prefs.startPage = p;
    library.save();
  }

  const closeOptions: { value: CloseAction; label: string }[] = [
    { value: 'ask', label: 'Demander' },
    { value: 'tray', label: 'Garder en arrière-plan' },
    { value: 'quit', label: 'Quitter Hangar' }
  ];

  function setCloseAction(a: CloseAction) {
    library.state.prefs.closeAction = a;
    library.save();
  }

  const tray = isMac ? 'la barre des menus' : 'la zone de notification';

  const themes: { value: Theme; label: string }[] = [
    { value: 'dark', label: 'Sombre' },
    { value: 'light', label: 'Clair' },
    { value: 'system', label: 'Appareil' }
  ];

  function setTheme(t: Theme) {
    library.state.theme = t;
    library.save();
  }

  const accent = $derived(library.state.accent.toLowerCase());
  const custom = $derived(!ACCENTS.some((a) => a.color === accent));

  // Pendant le glisser du sélecteur : aperçu en direct, enregistrement au relâcher.
  function setAccent(c: string, save = true) {
    library.state.accent = c;
    if (save) library.save();
  }

  // ─── Launchers et comptes ───

  /** Tag d'un store : Connecté, Détecté (launcher ou jeux trouvés), Non trouvé. */
  function tag(s: StoreId): { label: string; kind: 'conn' | 'ok' | 'off' } | null {
    if (s === 'local' || s === 'manual') return null;
    const a = accounts.byStore.get(s);
    if (a?.connected) return { label: 'Connecté', kind: 'conn' };
    if (a?.detected || (library.countsAll[s] ?? 0) > 0) return { label: 'Détecté', kind: 'ok' };
    return { label: 'Non trouvé', kind: 'off' };
  }

  let steamKey = $state('');
  let showSteamKey = $state(false);
  /** Formulaire de la clé Steam, déplié sous la ligne Steam. */
  let steamOpen = $state(false);

  async function connectSteam(e: Event) {
    e.preventDefault();
    if (await accounts.connectSteam(steamKey)) {
      steamKey = '';
      steamOpen = false;
    }
  }

  /** Aide d'une ligne de launcher : jeux trouvés, puis ce que dit le compte relié. */
  function storeHint(s: StoreId, a: AccountStatus | undefined): string {
    const here = plural(library.countsAll[s] ?? 0, 'jeu', 'jeux');
    if (!a?.connected) return here;
    const synced = a.syncedAt ? `, synchronisé ${relativeDay(a.syncedAt).toLowerCase()}` : '';
    return `${here} · ${plural(a.games, 'jeu', 'jeux')} sur le compte${synced}`;
  }

  /** Ce que le compte relié apporte de plus que les fichiers de l'appareil. */
  function gainHint(s: StoreId, a: AccountStatus): string {
    const parts: string[] = [];
    if (a.added) parts.push(`+${plural(a.added, 'jeu', 'jeux')} à installer`);
    if (a.playTime) parts.push(`temps de jeu de ${plural(a.playTime, 'jeu', 'jeux')}`);
    if (s === 'epic')
      parts.push(a.updates ? plural(a.updates, 'mise à jour trouvée', 'mises à jour trouvées') : 'suivi des mises à jour');
    if (s === 'steam') parts.push('succès sur la fiche des jeux');
    if (s === 'xbox') parts.push('succès, studio et date de sortie sur la fiche des jeux');
    return parts.length
      ? `Grâce au compte : ${parts.join(', ')}`
      : "Grâce au compte : rien de plus que ce que l'appareil montre déjà";
  }

  // ─── Bibliothèque ───

  function folderCount(dir: string): number {
    // Chemins Windows (\) et macOS (/) comparés sous la même forme.
    const norm = (p: string) => p.toLowerCase().replace(/\//g, '\\');
    const d = norm(dir).replace(/\\+$/, '') + '\\';
    return library.all.filter((g) => g.store === 'local' && norm(g.installDir ?? '').startsWith(d)).length;
  }

  // ─── Jaquettes ───

  /** Pas de clé SteamGridDB : alerte en haut de chaque section jusqu'à ce qu'elle soit ajoutée. */
  const needGrid = $derived(!library.state.prefs.steamGridDb);

  function goGrid() {
    go('covers');
    setTimeout(() => document.getElementById('sgdb-key')?.focus(), 50);
  }
</script>

{#snippet toggleRow(key: BoolPref, label: string, hint: string)}
  <div class="srow">
    <span class="txt"><span class="lbl">{label}</span><span class="hint">{hint}</span></span>
    <Toggle on={library.state.prefs[key]} {label} onchange={(v) => setPref(key, v)} />
  </div>
{/snippet}


<div class="screen scroll page settings-page">
  <h1>Paramètres</h1>

  <div class="layout">
    <nav class="subnav" aria-label="Sections des paramètres">
      {#each sections as s (s.id)}
        <button class="nav" class:on={section === s.id} aria-current={section === s.id ? 'page' : undefined} onclick={() => go(s.id)}>
          <Icon name={s.icon} size={17} />
          <span class="nl">{s.label}</span>
          {#if s.badge}<span class="badge num" aria-label="{s.badge} connecté{s.badge > 1 ? 's' : ''}">{s.badge}</span>{/if}
          {#if s.alert}<span class="alert-dot" role="img" aria-label="Clé SteamGridDB à ajouter"></span>{/if}
        </button>
      {/each}
    </nav>

    <div class="panel">
      {#key section}
        <header class="phead">
          <h2>{current.title ?? current.label}</h2>
          <p>{intro[section]}</p>
        </header>

        {#if needGrid && section !== 'covers'}
          <div class="grid-alert" role="alert">
            <span class="ga-ico"><Icon name="alert" size={18} stroke={2.2} /></span>
            <p>
              <strong>Ajoute ta clé SteamGridDB.</strong>
              Sans elle, les jeux absents de Steam (Riot, Battle.net, jeux locaux...) n'ont pas de vraie jaquette. C'est
              gratuit et prend deux minutes : Hangar te guide.
            </p>
            <button class="btn-s alarm" onclick={goGrid}>Ajouter ma clé</button>
          </div>
        {/if}

        <div class="groups">
          {#if section === 'account'}
            {@const s = cloud.status}
            {@const so = social.settings}
            {#if s.connected}
              <section class="group" aria-label="Ton compte">
                <h3>Ton compte</h3>
                {#if s.suspension}
                  {@const t = suspensionText(s.suspension)}
                  <div class="susp" role="status">
                    <Icon name="ban" size={18} />
                    <span><b>{t.title}</b><br />{t.body}</span>
                  </div>
                {/if}
                <div class="srow">
                  <span class="ico"><Icon name="user" size={18} /></span>
                  <span class="txt">
                    <span class="lbl">Compte Hangar</span>
                    <span class="hint ell">{s.user?.email ?? ''}</span>
                  </span>
                  {#if s.offline}<span class="tag off">Hors ligne</span>{:else}<span class="tag ok">Connecté</span>{/if}
                  <button class="btn-s" onclick={() => cloud.logout()}>Se déconnecter</button>
                </div>
                <div class="srow">
                  <span class="ico"><Icon name="refresh" size={18} /></span>
                  <span class="txt">
                    <span class="lbl">Synchronisation</span>
                    <span class="hint" aria-live="polite">{syncHint}</span>
                  </span>
                  <button
                    class="btn-s"
                    disabled={cloud.syncState === 'syncing' || s.suspension?.kind === 'total'}
                    onclick={() => cloud.sync()}
                    >Synchroniser maintenant</button
                  >
                </div>
                <p class="gdesc">
                  Tes favoris, collections, renommages, jaquettes Steam, jeux ajoutés à la main, réglages
                  d'apparence et ton temps de jeu suivent ton compte sur tous tes PC. Se déconnecter garde tout sur ce
                  PC.
                </p>
              </section>

              <section class="group" aria-label="Profil" aria-busy={profileBusy}>
                <h3>Profil</h3>
                <div class="srow">
                  <span class="ico"><Icon name="edit" size={18} /></span>
                  {#if editingPseudo}
                    <form class="sfield grow" onsubmit={savePseudo}>
                      <label class="sr-only" for="pseudo">Pseudo</label>
                      <input id="pseudo" maxlength="32" autocomplete="nickname" bind:value={pseudo} />
                      <button type="button" class="btn-s" onclick={() => (editingPseudo = false)}>Annuler</button>
                      <button type="submit" class="btn-s primary" disabled={profileBusy || pseudo.trim().length < 2}
                        >Enregistrer</button
                      >
                    </form>
                  {:else}
                    <span class="txt">
                      <span class="lbl">Pseudo</span>
                      <span class="hint ell"><UserName name={cloud.name} certified={social.settings?.certified} size={13} /></span>
                    </span>
                    <button
                      class="btn-s"
                      disabled={s.offline || profileBusy}
                      onclick={() => {
                        pseudo = s.user?.name ?? '';
                        editingPseudo = true;
                      }}><Icon name="edit" size={15} />Modifier</button
                    >
                  {/if}
                </div>
                <div class="srow">
                  <span class="avatar" aria-hidden="true"
                    >{#if cloud.avatar}<img src={cloud.avatar} alt="" />{:else}{cloud.initial}{/if}</span
                  >
                  <span class="txt">
                    <span class="lbl">Avatar</span>
                    <span class="hint">{cloud.avatar ? 'Visible sur tous tes PC.' : 'Choisis une image, puis recadre-la.'}</span>
                  </span>
                  <input
                    bind:this={avatarInput}
                    id="avatar-file"
                    class="sr-only"
                    type="file"
                    accept="image/png,image/jpeg,image/webp"
                    tabindex="-1"
                    aria-hidden="true"
                    onchange={(e) => pickImage(e, 'avatar')}
                  />
                  {#if cloud.avatar}
                    <button class="btn-s" disabled={s.offline || profileBusy} onclick={() => profileTask(() => cloud.removeAvatar())}
                      >Retirer</button
                    >
                  {/if}
                  <button class="btn-s" disabled={s.offline || profileBusy} onclick={() => avatarInput?.click()}
                    >{cloud.avatar ? "Changer l'avatar" : 'Choisir une image'}</button
                  >
                </div>
                {#if so}
                  <div class="srow">
                    <span class="ico"><Icon name="image" size={18} /></span>
                    <span class="txt">
                      <span class="lbl">Bannière du profil</span>
                      <span class="hint">{so.banner ? 'Affichée en haut de ton profil.' : 'Une image large, que tu recadres ensuite.'}</span>
                    </span>
                    <input
                      bind:this={bannerInput}
                      id="banner-file"
                      class="sr-only"
                      type="file"
                      accept="image/png,image/jpeg,image/webp"
                      tabindex="-1"
                      aria-hidden="true"
                      onchange={(e) => pickImage(e, 'banner')}
                    />
                    {#if so.banner}
                      <button class="btn-s" disabled={s.offline || profileBusy} onclick={() => social.removeBanner()}>Retirer</button>
                    {/if}
                    <button class="btn-s" disabled={s.offline || profileBusy} onclick={() => bannerInput?.click()}
                      >{so.banner ? 'Changer' : 'Choisir une image'}</button
                    >
                  </div>
                {/if}
                <div class="srow">
                  <span class="ico"><Icon name="star" size={18} /></span>
                  <span class="txt">
                    <span class="lbl">Jeux favoris</span>
                    <span class="hint"
                      >Jusqu'à {MAX_PROFILE_GAMES}, en haut de ton profil. À part des favoris de ta bibliothèque.</span
                    >
                    {#if favs.length}
                      <span class="feat" role="list" aria-label="Jeux favoris">
                        {#each favs as g (g.id)}
                          <span class="fchip on" role="listitem"
                            >{g.name}<button class="fx" aria-label="Retirer {g.name} des jeux favoris" onclick={() => removeFav(g.id)}
                              ><Icon name="x" size={12} stroke={2.4} /></button
                            ></span
                          >
                        {/each}
                      </span>
                    {/if}
                  </span>
                  <button class="btn-s" onclick={() => (ui.modal = { kind: 'profileGames' })}
                    >{favs.length ? 'Modifier' : 'Choisir'}</button
                  >
                </div>
                {#if library.state.collections.length}
                  <div class="srow">
                    <span class="ico"><Icon name="layers" size={18} /></span>
                    <span class="txt">
                      <span class="lbl">Collections mises en avant</span>
                      <span class="hint">Jusqu'à {MAX_FEATURED}, sur ton profil, avec leurs jeux.</span>
                      <span class="feat" role="group" aria-label="Collections mises en avant">
                        {#each library.state.collections as c (c.id)}
                          {@const on = library.state.prefs.showcase.includes(c.id)}
                          <button class="fchip" class:on aria-pressed={on} onclick={() => toggleFeatured(c.id)}
                            >{#if on}<Icon name="check" size={13} stroke={2.4} />{/if}{c.name}</button
                          >
                        {/each}
                      </span>
                    </span>
                  </div>
                {/if}
                {#if so?.enabled}
                  <div class="srow">
                    <span class="ico"><Icon name="eye" size={18} /></span>
                    <span class="txt">
                      <span class="lbl">Mon profil</span>
                      <span class="hint">Tel que le voient tes amis, dans Hangar.</span>
                    </span>
                    <button class="btn-s" onclick={() => ui.profile(social.me)}>Voir</button>
                  </div>
                {:else}
                  <p class="gdesc">
                    Ton profil n'est visible que par tes amis : active-les dans Amis et confidentialité pour le
                    partager.
                  </p>
                {/if}
              </section>

              <section class="group" aria-label="Postes reliés">
                <h3>Postes reliés</h3>
                {#each s.devices as d (d.id)}
                  <div
                    class="srow"
                    class:off={!d.connected}
                    {@attach contextMenu(() =>
                      renaming === d.id || s.offline
                        ? null
                        : {
                            label: d.name,
                            items: () =>
                              d.current
                                ? [{ label: 'Renommer ce poste', icon: 'edit', run: () => ((renaming = d.id), (newName = d.name)) }]
                                : d.connected
                                  ? [{ label: 'Déconnecter', icon: 'logout', danger: true, run: () => cloud.forgetDevice(d.id) }]
                                  : []
                          }
                    )}
                  >
                    <span class="ico"><Icon name="monitor" size={18} /></span>
                    {#if renaming === d.id}
                      <form class="sfield grow" onsubmit={saveName}>
                        <label class="sr-only" for="device-name">Nom de ce poste</label>
                        <input id="device-name" maxlength="60" autocomplete="off" bind:value={newName} />
                        <button type="button" class="btn-s" onclick={() => (renaming = null)}>Annuler</button>
                        <button type="submit" class="btn-s primary" disabled={!newName.trim()}>Enregistrer</button>
                      </form>
                    {:else}
                      {@const played = library.deviceTotal(d.current ? library.state.deviceId : d.id)}
                      <span class="txt">
                        <span class="lbl ell">{d.name}</span>
                        <span class="hint"
                          >{d.connected ? `Vu : ${relativeDay(d.lastSeen).toLowerCase()}` : 'Déconnecté'}{played > 0
                            ? ` · ${hoursLabel(played)} de jeu`
                            : ''}</span
                        >
                      </span>
                      {#if d.current}<span class="tag conn">Ce PC</span>{/if}
                      {#if d.current && !s.offline}
                        <button
                          class="btn-s"
                          aria-label="Renommer {d.name}"
                          onclick={() => {
                            renaming = d.id;
                            newName = d.name;
                          }}><Icon name="edit" size={15} />Renommer</button
                        >
                      {:else if d.connected && !s.offline}
                        <button class="btn-s danger" aria-label="Déconnecter {d.name}" onclick={() => cloud.forgetDevice(d.id)}
                          >Déconnecter</button
                        >
                      {/if}
                    {/if}
                  </div>
                {:else}
                  <p class="sempty">Liste indisponible hors ligne.</p>
                {/each}
              </section>

              <section class="group" aria-label="Tes données">
                <h3>Tes données</h3>
                <div class="srow">
                  <span class="ico"><Icon name="download" size={18} /></span>
                  <span class="txt">
                    <span class="lbl">Exporter mes données</span>
                    <span class="hint">Tout ce que le compte garde, dans un fichier JSON.</span>
                  </span>
                  <button class="btn-s" disabled={s.offline} onclick={() => cloud.exportData()}>Exporter</button>
                </div>
                <div class="srow">
                  <span class="ico"><Icon name="trash" size={18} /></span>
                  <span class="txt">
                    <span class="lbl">Supprimer mon compte</span>
                    <span class="hint">Efface le compte et tout son contenu. Ce PC garde ses jeux et réglages.</span>
                  </span>
                  <button class="btn-s danger" disabled={s.offline} onclick={() => (ui.modal = { kind: 'cloudDelete' })}
                    >Supprimer</button
                  >
                </div>
                <p class="gdesc">
                  Un compte sans aucune connexion pendant 2 ans est supprimé, après un e-mail de rappel un mois
                  avant.
                </p>
              </section>
            {:else}
              <section class="group" aria-label="Compte Hangar">
                <h3>Se connecter</h3>
                <p class="gdesc">
                  Un compte Hangar gardera tes favoris, collections, renommages et réglages, et les retrouvera sur tes
                  autres PC. Ton navigateur s'ouvre pour te connecter avec un code reçu par e-mail, Discord ou Google.
                </p>
                <div class="srow actions">
                  {#if cloud.busy}
                    <span class="hint">Termine la connexion dans ton navigateur...</span>
                    <button class="btn-s" onclick={() => cloud.cancel()}>Annuler</button>
                  {:else}
                    <button class="btn-s primary" onclick={() => cloud.login()}
                      ><Icon name="user" size={15} />Se connecter</button
                    >
                  {/if}
                </div>
              </section>
            {/if}
          {:else if section === 'friends'}
            {@const so = social.settings}
            <section class="group" aria-label="Amis">
              <h3>Amis</h3>
              <div class="srow">
                <span class="ico"><Icon name="users" size={18} /></span>
                <span class="txt">
                  <span class="lbl">Activer les amis</span>
                  <span class="hint"
                    >{so?.enabled
                      ? "Tes amis te voient en ligne et peuvent t'écrire."
                      : cloud.status.suspension
                        ? suspensionText(cloud.status.suspension).short
                        : 'Désactivés : personne ne peut te trouver, tu apparais hors ligne.'}</span
                  >
                </span>
                <Toggle
                  on={so?.enabled === true}
                  label="Activer les amis"
                  disabled={!!cloud.status.suspension && !so?.enabled}
                  onchange={(v) => void social.setEnabled(v)}
                />
              </div>
              {#if so?.enabled}
                <div class="srow">
                  <span class="ico"><Icon name="userPlus" size={18} /></span>
                  <span class="txt">
                    <span class="lbl">Code ami</span>
                    <span class="hint mono">{prettyCode(so.code)}</span>
                  </span>
                  <button class="btn-s" onclick={copyFriendCode}>Copier</button>
                  <button class="btn-s" onclick={() => social.setSettings({ newCode: true })}>Nouveau code</button>
                </div>
                <div class="srow">
                  <span class="ico"><Icon name="search" size={18} /></span>
                  <span class="txt">
                    <span class="lbl">Me trouver par mon pseudo</span>
                    <span class="hint">Sinon, seul ton code ami permet de t'ajouter.</span>
                  </span>
                  <Toggle on={so.findable} label="Me trouver par mon pseudo" onchange={(v) => void social.setSettings({ findable: v })} />
                </div>
              {/if}
            </section>

            <section class="group" aria-label="Confidentialité">
              <h3>Confidentialité</h3>
              {#if so?.enabled}
                {#each PRIVACY as p (p.key)}
                  <div class="srow">
                    <span class="ico"><Icon name={p.key === 'status' ? 'globe' : p.key === 'game' ? 'gamepad' : p.key === 'play' ? 'refresh' : 'layers'} size={18} /></span>
                    <span class="txt">
                      <span class="lbl">{p.label}</span>
                      <span class="hint">{p.hint}</span>
                    </span>
                    <Dropdown
                      label={p.label}
                      bind:value={() => so.privacy[p.key], (v) => void social.setSettings({ privacy: { [p.key]: v } })}
                      options={VISIBILITY}
                    />
                  </div>
                {/each}
              {/if}
              <div class="srow">
                <span class="ico"><Icon name="flag" size={18} /></span>
                <span class="txt">
                  <span class="lbl">Politique de confidentialité</span>
                  <span class="hint">Ce que le compte garde, où, combien de temps, et tes droits.</span>
                </span>
                <button class="btn-s" onclick={() => api.openLink('privacy').catch(() => {})}>Lire</button>
              </div>
              <p class="gdesc">
                {#if so?.enabled}
                  « Mes amis » : seulement les comptes que tu as acceptés. Tes messages sont chiffrés sur le serveur et
                  supprimés avec ton compte. Un compte bloqué ne te voit plus et ne peut plus t'écrire.
                {:else}
                  Amis désactivés : personne ne voit ton activité ni ton profil.
                {/if}
              </p>
            </section>
          {:else if section === 'general'}
            <section class="group" aria-label="Comportement">
              <h3>Comportement</h3>
              {@render toggleRow('minimizeOnLaunch', "Réduire Hangar au lancement d'un jeu", 'La fenêtre revient quand tu quittes le jeu.')}
              {@render toggleRow('startWithWindows', `Démarrer avec ${os}`, "Hangar s'ouvre en arrière-plan à la connexion.")}
              <div class="srow">
                <span class="txt"
                  ><span class="lbl">Jeux web</span><span class="hint">Onglet des jeux navigateur (.io et autres), ouverts dans une fenêtre Hangar.</span></span
                >
                <Toggle
                  on={library.state.prefs.webGames === true}
                  label="Jeux web"
                  onchange={(v) => {
                    library.state.prefs.webGames = v;
                    library.save();
                  }}
                />
              </div>
              <div class="srow">
                <span class="txt"
                  ><span class="lbl">Onglet de départ</span><span class="hint">L'onglet sur lequel Hangar s'ouvre.</span></span
                >
                <Dropdown label="Onglet de départ" bind:value={() => startPage, setStartPage} options={startOptions} />
              </div>
            </section>

            <section class="group" aria-label="Bureau">
              <h3>Bureau</h3>
              <div class="srow">
                <span class="txt"
                  ><span class="lbl">En fermant la fenêtre</span><span class="hint"
                    >En arrière-plan, Hangar reste dans {tray} avec tes jeux récents ; « Quitter Hangar » dans son menu ferme vraiment l'app.</span
                  ></span
                >
                <Dropdown label="En fermant la fenêtre" bind:value={() => library.state.prefs.closeAction, setCloseAction} options={closeOptions} />
              </div>
              {@render toggleRow(
                'globalShortcut',
                `Raccourci ${ui.desktop?.shortcut ?? 'Ctrl+Alt+H'}`,
                ui.desktop && !ui.desktop.shortcutOk && library.state.prefs.globalShortcut
                  ? 'Un autre programme utilise déjà ce raccourci.'
                  : "Affiche ou cache Hangar depuis n'importe quelle app."
              )}
              {#if ui.desktop?.presenceAvailable}
                {@render toggleRow(
                  'discordPresence',
                  'Afficher mon jeu sur Discord',
                  "Tes amis Discord voient « Joue à » avec le nom du jeu. Passe par l'app Discord de cet appareil."
                )}
              {/if}
              <div class="srow">
                <span class="txt"
                  ><span class="lbl">Configuration de départ</span><span class="hint"
                    >Launchers, jeux locaux, jaquettes, couleur, jeux web et onglet de départ, en six étapes.</span
                  ></span
                >
                <button class="btn-s" onclick={() => (ui.modal = { kind: 'onboarding' })}>Revoir</button>
              </div>
            </section>

            <section class="group" aria-label="Mise à jour">
              <h3>Mise à jour</h3>
              <div class="srow">
                <span class="txt">
                  <span class="lbl">Hangar {version}</span>
                  <span class="hint" aria-live="polite">{updater.label}</span>
                </span>
                {#if version && notesBetween(RELEASES, null, notesVersion(RELEASES, version, false)).length}
                  <button
                    class="btn-s"
                    onclick={() =>
                      (ui.modal = { kind: 'whatsNew', version: notesVersion(RELEASES, version, false), since: null, manual: true })}
                    >Nouveautés</button
                  >
                {/if}
                {#if updater.phase === 'available'}
                  <button class="btn-s primary" onclick={() => updater.request()}>Installer et redémarrer</button>
                {:else}
                  <button
                    class="btn-s"
                    disabled={updater.phase === 'checking' || updater.phase === 'installing'}
                    onclick={() => updater.check()}
                    ><Icon name="refresh" size={15} class={updater.phase === 'checking' ? 'spin' : ''} />Rechercher</button
                  >
                {/if}
              </div>
            </section>

            <p class="hint marks">
              Hangar est un projet indépendant, sans affiliation ni partenariat avec Valve, Epic Games, GOG, Ubisoft, Electronic Arts, Blizzard, Riot Games, Rockstar Games ou Microsoft. Les noms, logos et jaquettes appartiennent à leurs propriétaires respectifs et servent uniquement à identifier les launchers et les jeux.
            </p>
          {:else if section === 'appearance'}
            <section class="group" aria-label="Thème">
              <h3>Thème</h3>
              <div class="srow">
                <span class="txt"
                  ><span class="lbl">Mode</span><span class="hint">« Appareil » suit le réglage clair ou sombre de {os}.</span></span
                >
                <Segmented value={library.state.theme} options={themes} label="Thème" onchange={setTheme} />
              </div>
            </section>

            <section class="group" aria-label="Couleur d'accent">
              <h3>Couleur d'accent</h3>
              <div class="srow">
                <span class="txt"
                  ><span class="lbl">Teinte</span><span class="hint">Boutons, sélection et lueurs.</span></span
                >
                <div class="swatches">
                  <div class="swatches" role="radiogroup" aria-label="Couleur d'accent">
                    {#each ACCENTS as a (a.color)}
                      {@const on = accent === a.color}
                      <button
                        class="sw"
                        class:on
                        role="radio"
                        aria-checked={on}
                        aria-label="Accent {a.name}"
                        title={a.name}
                        style:background={a.color}
                        onclick={() => setAccent(a.color)}
                      ></button>
                    {/each}
                  </div>
                  <label class="sw custom" class:on={custom} title="Couleur personnalisée" style:background={custom ? accent : undefined}>
                    <span class="sr-only">Couleur personnalisée</span>
                    {#if !custom}<Icon name="plus" size={15} stroke={2.2} />{/if}
                    <input
                      type="color"
                      value={accent}
                      oninput={(e) => setAccent(e.currentTarget.value, false)}
                      onchange={(e) => setAccent(e.currentTarget.value)}
                    />
                  </label>
                </div>
              </div>
            </section>
          {:else if section === 'pad'}
            <section class="group" aria-label="Mode manette">
              <h3>Mode manette</h3>
              <div class="srow pad-on">
                <span class="txt"
                  ><span class="lbl">Activer le mode manette</span><span class="hint"
                    >{padFromAnywhere
                      ? "Start et le bouton central de la manette (Xbox, PS, Home) ouvrent Hangar en plein écran, même depuis un jeu ou une autre app. Rappuyer te ramène où tu étais."
                      : 'Start et le bouton central de la manette (Xbox, PS, Home) ouvrent Hangar en plein écran.'}</span
                  ></span
                >
                <Toggle on={library.state.prefs.padButton} label="Activer le mode manette" onchange={(v) => setPref('padButton', v)} />
              </div>
              <p class="pad-note"><Icon name="alert" size={14} />{padNote}</p>
              <div class="srow">
                <span class="txt"
                  ><span class="lbl">Ouvrir le mode manette</span><span class="hint"
                    >Tout Hangar en plein écran : A pour choisir ou jouer, B pour revenir, LB / RB pour changer d'onglet, Start pour les options. Au clavier : flèches, Entrée, Échap.</span
                  ></span
                >
                {#if ui.big}
                  <button class="btn-s" onclick={() => ui.closeBig(true)}>Quitter</button>
                {:else}
                  <button class="btn-s" onclick={() => (ui.big = true)}><Icon name="gamepad" size={15} />Ouvrir</button>
                {/if}
              </div>
              {@render toggleRow(
                'padAtLogin',
                `Ouvrir au démarrage ${isMac ? 'du Mac' : 'du PC'}`,
                `Hangar démarre avec ${os} directement en mode manette, en plein écran. Active aussi « Démarrer avec ${os} ».`
              )}
            </section>

            <section class="group" aria-label="Selon ta manette">
              <h3>Selon ta manette</h3>
              <p class="gdesc">Ce qui peut déjà utiliser le bouton central et s'ouvrir par-dessus Hangar.</p>
              <PadTips />
            </section>
          {:else if section === 'launchers'}
            <section class="group" aria-label="Launchers et comptes">
              <h3>Tes launchers</h3>
              {#each stores as s (s)}
                {@const on = !library.state.disabledStores.includes(s)}
                {@const t = tag(s)}
                {@const a = accounts.byStore.get(s)}
                <div class="srow" class:off={!on}>
                  <span class="ico"><StoreLogo store={s} size={20} /></span>
                  <span class="txt">
                    <span class="lbl ell"
                      >{STORES[s].label}{#if a?.connected && a.user}<span class="user"> · {a.user}</span>{/if}</span
                    >
                    {#if a?.connected && a.error}
                      <span class="hint err">{a.error}</span>
                    {:else}
                      <span class="hint">{storeHint(s, a)}</span>
                      {#if a?.connected}<span class="hint gain">{gainHint(s, a)}</span>{/if}
                    {/if}
                  </span>
                  {#if t}<span class="tag {t.kind}">{t.label}</span>{/if}
                  {#if a?.connectable}
                    {#if a.connected}
                      <button class="btn-s" onclick={() => accounts.disconnect(s)}>Déconnecter</button>
                    {:else if s === 'steam'}
                      <button
                        class="btn-s"
                        class:primary={!steamOpen}
                        aria-expanded={steamOpen}
                        aria-controls="steam-form"
                        onclick={() => (steamOpen = !steamOpen)}>{steamOpen ? 'Annuler' : 'Relier'}</button
                      >
                    {:else if s === 'xbox' && accounts.xboxCode}
                      <button class="btn-s" aria-controls="xbox-code" onclick={() => accounts.cancelXbox()}>Annuler</button>
                    {:else if s === 'xbox'}
                      <button class="btn-s primary" disabled={!!accounts.busy} onclick={() => accounts.connectXbox()}
                        >{accounts.busy === s ? 'Connexion...' : 'Relier'}</button
                      >
                    {:else}
                      <button class="btn-s primary" disabled={!!accounts.busy} onclick={() => accounts.connect(s)}
                        >{accounts.busy === s ? 'Connexion...' : 'Relier'}</button
                      >
                    {/if}
                  {/if}
                  <Toggle {on} label="Activer {STORES[s].label}" onchange={(v) => library.setStoreEnabled(s, v)} />
                </div>
                {#if s === 'steam' && steamOpen && !a?.connected}
                  <form class="sub" id="steam-form" onsubmit={connectSteam}>
                    <label class="lbl" for="steam-key">Clé d'API Web Steam</label>
                    <span class="hint"
                      >Pour tous tes jeux Steam et ton temps de jeu. Steam ne propose pas de connexion pour les apps : il
                      faut une clé personnelle, gratuite, qui se crée en une minute.</span
                    >
                    <ol class="steps">
                      <li>
                        Clique sur <strong>Créer ma clé</strong> : la page Steam s'ouvre dans ton navigateur. Connecte-toi
                        avec ton compte Steam si elle le demande.
                      </li>
                      <li>
                        Dans <strong>Nom de domaine</strong>, écris <strong>localhost</strong>, accepte les conditions
                        d'utilisation, puis clique sur <strong>Enregistrer</strong>.
                      </li>
                      <li>
                        Copie la clé affichée (32 lettres et chiffres), colle-la ci-dessous et clique sur
                        <strong>Connecter</strong>.
                      </li>
                    </ol>
                    <span class="hint"
                      >Hangar l'associe au compte Steam ouvert en dernier sur cet appareil. Steam refuse de créer une clé
                      aux comptes limités (aucun achat de 5 $ ou plus) : dans ce cas, Hangar affiche quand même les jeux
                      installés.</span
                    >
                    <div class="sfield">
                    <input
                      id="steam-key"
                      type={showSteamKey ? 'text' : 'password'}
                      autocomplete="off"
                      spellcheck="false"
                      maxlength="64"
                      placeholder="32 caractères"
                      bind:value={steamKey}
                    />
                    <button type="button" class="btn-s" onclick={() => (showSteamKey = !showSteamKey)}
                      >{showSteamKey ? 'Masquer' : 'Afficher'}</button
                    >
                    <button type="button" class="btn-s" onclick={() => api.openLink('steam-api-key').catch(() => {})}
                      >Créer ma clé</button
                    >
                    <button type="submit" class="btn-s primary" disabled={!steamKey.trim() || !!accounts.busy}
                      >{accounts.busy === 'steam' ? 'Vérification...' : 'Connecter'}</button
                    >
                  </div>
                </form>
                {/if}
                {#if s === 'xbox' && accounts.xboxCode && !a?.connected}
                  <div class="sub" id="xbox-code">
                    <span class="lbl">Code de connexion Xbox</span>
                    <ol class="steps">
                      <li>La page <strong>microsoft.com/link</strong> vient de s'ouvrir dans ton navigateur.</li>
                      <li>Colle ce code (il est déjà copié), puis connecte-toi avec ton compte Xbox et accepte.</li>
                      <li>Reviens ici : Hangar ajoute tes jeux tout seul.</li>
                    </ol>
                    <div class="sfield">
                      <span class="xcode" aria-label="Code {accounts.xboxCode.split('').join(' ')}">{accounts.xboxCode}</span>
                      <button type="button" class="btn-s" onclick={() => accounts.copyXboxCode()}>Copier</button>
                      <button type="button" class="btn-s" onclick={() => api.openLink('microsoft-link').catch(() => {})}
                        >Ouvrir la page</button
                      >
                    </div>
                    <span class="hint" aria-live="polite">En attente de la connexion...</span>
                  </div>
                {/if}
              {/each}
            </section>

            <aside class="trust">
              <Icon name="check" size={16} stroke={2.2} />
              <p>
                « Relier » ouvre la page de connexion officielle du launcher : Hangar ne voit jamais ton mot de passe.
                Clés et jetons restent dans le coffre de {os}, jamais dans les fichiers de Hangar. Pour Xbox, tu saisis un
                code sur la page Microsoft ; Hangar ajoute ensuite les jeux PC déjà lancés avec ton compte. Ubisoft Connect, EA app et Battle.net n'offrent pas de connexion sûre aux
                apps tierces : Hangar y lit seulement les jeux de cet appareil.
              </p>
            </aside>

            <section class="group" aria-label="Jeux non installés">
              <h3>Jeux non installés</h3>
              {@render toggleRow(
                'showUninstalled',
                'Afficher les jeux non installés',
                'Onglet « À installer » avec les jeux de tes launchers qui ne sont pas sur cet appareil.'
              )}
            </section>
          {:else if section === 'library'}
            <section class="group" aria-label="Dossiers de jeux locaux">
              <h3>Dossiers de jeux locaux</h3>
              <p class="gdesc">Chaque sous-dossier devient un jeu. Le launcher du jeu est lancé en priorité.</p>
              {#each library.state.localFolders as f (f)}
                <div
                  class="srow"
                  {@attach contextMenu(() => ({
                    label: f,
                    items: () => [
                      { label: 'Copier le chemin', icon: 'copy', run: () => copyText(f, 'Chemin copié.') },
                      'sep',
                      { label: 'Retirer le dossier', icon: 'trash', danger: true, run: () => removeFolder(f) }
                    ]
                  }))}
                >
                  <span class="ico"><Icon name="folder" size={18} /></span>
                  <span class="txt"><span class="lbl mono ell">{f}</span><span class="hint">{plural(folderCount(f), 'jeu', 'jeux')}</span></span>
                  <button class="btn-s danger" aria-label="Retirer {f}" onclick={() => removeFolder(f)}>Retirer</button>
                </div>
              {/each}
              <div class="srow actions">
                <button class="btn-s" onclick={addFolder}><Icon name="plus" size={15} stroke={2} />Ajouter un dossier</button>
              </div>
            </section>

            <section class="group" aria-label="Jeux ajoutés à la main">
              <h3>Jeux ajoutés à la main</h3>
              {#each library.state.manualGames as g (g.id)}
                <div
                  class="srow"
                  {@attach contextMenu(() => ({
                    label: library.name(g),
                    items: () => [
                      { label: 'Voir la fiche', icon: 'grid', run: () => ui.open(g.id) },
                      { label: 'Copier le chemin', icon: 'copy', run: () => copyText(g.launch.target, 'Chemin copié.') },
                      'sep',
                      { label: 'Retirer de Hangar', icon: 'trash', danger: true, run: () => removeManualGame(g.id) }
                    ]
                  }))}
                >
                  <span class="txt"><span class="lbl ell">{library.name(g)}</span><span class="hint mono ell">{g.launch.target}</span></span>
                  <button class="btn-s danger" onclick={() => removeManualGame(g.id)}><Icon name="trash" size={15} />Retirer</button>
                </div>
              {:else}
                <p class="sempty">Aucun jeu ajouté à la main.</p>
              {/each}
              <div class="srow actions">
                <button class="btn-s" onclick={() => { ui.modal = { kind: 'add' }; }}
                  ><Icon name="plus" size={15} stroke={2} />Ajouter un jeu</button
                >
              </div>
            </section>

            <section class="group" aria-label="Jeux masqués">
              <h3>Jeux masqués</h3>
              <p class="gdesc">Ils restent installés, Hangar ne les affiche simplement plus.</p>
              {#each hidden as g (g.id)}
                <div
                  class="srow"
                  {@attach contextMenu(() => ({
                    label: library.name(g),
                    items: () => [{ label: 'Afficher de nouveau', icon: 'eye', run: () => library.unhide(g.id) }]
                  }))}
                >
                  <span class="ico"><StoreLogo store={g.store} size={18} /></span>
                  <span class="txt"><span class="lbl ell">{library.name(g)}</span></span>
                  <button class="btn-s" onclick={() => library.unhide(g.id)}><Icon name="eye" size={15} />Afficher</button>
                </div>
              {:else}
                <p class="sempty">Aucun jeu masqué.</p>
              {/each}
            </section>
          {:else}
            <section class="group" aria-label="Jaquettes">
              <h3>Recherche automatique</h3>
              {@render toggleRow(
                'autoCovers',
                'Jaquettes automatiques',
                'Cherche la jaquette et la bannière de chaque jeu (store, Steam, SteamGridDB).'
              )}
            </section>

            <section class="group" aria-label="SteamGridDB">
              <h3>SteamGridDB <span class="opt" class:need={needGrid}>{needGrid ? 'à faire' : 'activé'}</span></h3>
              <div class="sgdb">
                {#if needGrid}
                  <p class="sgdb-intro">
                    <strong>SteamGridDB</strong> est un site communautaire gratuit d'images de jeux. Hangar trouve seul les
                    jaquettes des jeux Steam ; pour tous les autres (Riot, Battle.net, Minecraft, Xbox, jeux locaux...), il
                    lui faut ta clé personnelle. Sans elle, ces jeux gardent une jaquette générée.
                  </p>
                {/if}
                <SteamGridSetup removable />
              </div>
            </section>
          {/if}
        </div>
      {/key}
    </div>
  </div>
</div>

<style>
  .page {
    flex: 1;
    padding: 8px 28px 48px;
  }

  h1 {
    font-size: 34px;
    font-weight: 800;
    letter-spacing: -0.9px;
    margin-bottom: 24px;
  }

  .layout {
    display: grid;
    grid-template-columns: 210px minmax(0, 1fr);
    gap: 32px;
    align-items: start;
    max-width: 1080px;
  }

  /* ─── Navigation des sections ─── */

  .subnav {
    position: sticky;
    top: 8px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .nav {
    position: relative;
    display: flex;
    align-items: center;
    gap: 11px;
    height: 40px;
    padding: 0 12px;
    border-radius: 11px;
    color: var(--text-nav);
    font-size: 14px;
    font-weight: 550;
    text-align: left;
    transition:
      background 0.18s,
      color 0.18s;
  }

  .nav:hover {
    background: var(--surface-2);
    color: var(--strong);
  }

  .nav.on {
    background: var(--surface-3);
    color: var(--strong);
  }

  .nav.on::before {
    content: '';
    position: absolute;
    left: -10px;
    top: 11px;
    bottom: 11px;
    width: 3px;
    border-radius: 3px;
    background: var(--accent);
  }

  .nav.on :global(svg) {
    color: var(--accent);
  }

  .nl {
    flex: 1;
  }

  .badge {
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    display: grid;
    place-items: center;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-text);
    font-size: 11.5px;
    font-weight: 700;
  }

  .alert-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    margin-left: auto;
    background: var(--danger);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--danger) 25%, transparent);
  }

  /* ─── Panneau ─── */

  /* Clé SteamGridDB manquante : rappel en haut de chaque section. */
  .grid-alert {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 18px;
    padding: 14px 16px;
    border-radius: var(--r-section);
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--danger) 45%, transparent);
    animation: hgFade 0.3s ease both;
  }

  .ga-ico {
    flex-shrink: 0;
    color: var(--danger-text);
  }

  .btn-s.alarm {
    background: var(--danger);
    border-color: transparent;
    color: #fff;
    font-weight: 600;
  }

  .btn-s.alarm:hover {
    background: color-mix(in srgb, var(--danger) 85%, #fff);
  }

  .grid-alert p {
    flex: 1;
    min-width: 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-3);
  }

  .grid-alert strong,
  .sgdb-intro strong {
    color: var(--strong);
  }

  .sgdb {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 12px 0 18px;
  }

  .sgdb-intro {
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-3);
  }


  .panel {
    min-width: 0;
  }

  .phead {
    margin-bottom: 18px;
    animation: hgFade 0.3s ease both;
  }

  .phead h2 {
    font-size: 22px;
    font-weight: 750;
    letter-spacing: -0.4px;
  }

  .phead p {
    margin-top: 5px;
    color: var(--muted);
    font-size: 13.5px;
  }

  .groups {
    display: flex;
    flex-direction: column;
    gap: 18px;
    animation: hgFade 0.35s ease both;
  }

  .group {
    padding: 6px 20px;
    border-radius: var(--r-section);
    background: var(--surface-1);
    border: 1px solid rgb(var(--ink) / 0.06);
    min-width: 0;
  }

  .group h3 {
    padding: 14px 0 4px;
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.6px;
    text-transform: uppercase;
    color: var(--muted);
  }

  .opt {
    margin-left: 6px;
    font-weight: 600;
    letter-spacing: 0;
    text-transform: none;
    color: var(--muted-2);
  }

  .opt.need {
    color: var(--danger-text);
  }

  .susp {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    margin: 0 0 10px;
    padding: 12px 14px;
    border-radius: var(--r-btn);
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--danger) 40%, transparent);
    color: var(--text-soft);
    line-height: 1.5;
  }

  .susp :global(svg) {
    flex: none;
    margin-top: 2px;
    color: var(--danger-text);
  }

  .susp b {
    color: var(--strong);
  }

  .gdesc {
    padding-bottom: 6px;
    font-size: 13px;
    color: var(--muted);
  }

  .srow {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 60px;
    padding: 12px 0;
    border-top: 1px solid var(--border-1);
    min-width: 0;
  }

  .group h3 + .srow,
  .gdesc + .srow {
    border-top: none;
  }

  /* Ligne avec un champ : le champ passe sous le texte. */
  .srow.actions {
    min-height: 0;
    padding: 12px 0 14px;
  }

  /* Rappel sous « Activer le mode manette ». */
  .srow.pad-on {
    padding-bottom: 6px;
  }

  .pad-note {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    padding: 0 0 14px;
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--muted);
  }

  .pad-note :global(svg) {
    flex-shrink: 0;
    margin-top: 2px;
    color: var(--star);
  }

  .srow.off .lbl,
  .srow.off .ico {
    opacity: 0.5;
  }

  .ico {
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    display: grid;
    place-items: center;
    border-radius: 9px;
    background: rgb(var(--ink) / 0.05);
    color: var(--text-3);
  }

  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .lbl {
    font-size: 14px;
    font-weight: 550;
    color: var(--text);
  }

  .lbl.mono {
    font-size: 13px;
    font-weight: 500;
  }

  .user {
    font-weight: 450;
    color: var(--muted);
  }

  .hint {
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--muted);
  }

  .hint.marks {
    padding: 0 20px;
    text-wrap: pretty;
  }

  .hint.err {
    color: var(--danger-text);
  }

  .ell {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sempty {
    padding: 4px 0 12px;
    font-size: 13px;
    color: var(--muted);
  }

  .tag {
    flex-shrink: 0;
    height: 22px;
    padding: 0 9px;
    display: inline-flex;
    align-items: center;
    border-radius: 999px;
    font-size: 11.5px;
    font-weight: 650;
    white-space: nowrap;
  }

  .tag.conn {
    background: var(--accent-soft);
    color: var(--accent-text);
  }

  .tag.ok {
    background: color-mix(in srgb, var(--success) 14%, transparent);
    color: var(--success-text);
  }

  .tag.off {
    background: rgb(var(--ink) / 0.05);
    color: var(--muted);
  }

  /* ─── Champs et boutons ─── */

  .sfield {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }

  .sfield.grow {
    flex: 1;
    min-width: 0;
  }

  /* Compte Hangar : initiale sur fond d'accent tant qu'il n'y a pas d'avatar. */
  .avatar {
    width: 36px;
    height: 36px;
    flex-shrink: 0;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--accent);
    color: #fff;
    font-size: 15px;
    font-weight: 700;
    overflow: hidden;
  }

  .avatar img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .sfield input {
    flex: 1 1 220px;
    min-width: 0;
    height: 36px;
    padding: 0 12px;
    border-radius: 10px;
    background: var(--surface-2);
    border: 1px solid var(--border-2);
    color: var(--strong);
    font-family: var(--mono);
    font-size: 13px;
    outline: none;
  }

  .sfield input:focus {
    border-color: color-mix(in srgb, var(--accent) 60%, transparent);
    box-shadow: 0 0 0 4px var(--accent-soft);
  }

  /* Jeux favoris et collections mises en avant (Amis > Ton profil). */
  .feat {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }

  .fchip {
    height: 30px;
    padding: 0 12px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border-radius: 999px;
    border: 1px solid var(--border-2);
    font-size: 12.5px;
    color: var(--text-3);
  }

  .fchip:hover {
    background: var(--surface-3);
  }

  .fchip.on {
    border-color: color-mix(in srgb, var(--accent) 50%, transparent);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    color: var(--accent-text);
  }

  /* Jeu favori choisi : nom et croix pour le retirer. */
  span.fchip {
    padding-right: 4px;
  }

  .fx {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: inherit;
  }

  .fx:hover {
    background: color-mix(in srgb, var(--accent) 24%, transparent);
  }

  .btn-s {
    height: 34px;
    padding: 0 14px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    border-radius: 999px;
    border: 1px solid rgb(var(--ink) / 0.09);
    background: rgb(var(--ink) / 0.03);
    font-size: 13px;
    color: var(--text-3);
    white-space: nowrap;
    flex-shrink: 0;
    transition:
      background 0.18s,
      color 0.18s;
  }

  .btn-s:hover {
    background: var(--surface-3);
    color: var(--strong);
  }

  .btn-s.primary {
    background: var(--accent);
    border-color: transparent;
    color: #fff;
    font-weight: 600;
  }

  .btn-s.primary:hover {
    background: color-mix(in srgb, var(--accent) 85%, #fff);
  }

  .btn-s.danger:hover {
    background: color-mix(in srgb, var(--danger) 14%, transparent);
    color: var(--danger-text);
  }

  .btn-s:disabled {
    opacity: 0.45;
    cursor: default;
  }

  /* Formulaire déplié sous une ligne (clé Steam). */
  .sub {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 0 0 16px 46px;
    animation: hgFade 0.25s ease both;
  }

  .sub .sfield {
    margin-top: 6px;
  }

  /* Code de connexion Xbox, à recopier sur microsoft.com/link. */
  .xcode {
    font-family: var(--mono);
    font-size: 20px;
    font-weight: 700;
    letter-spacing: 3px;
    color: var(--strong);
    padding: 4px 12px;
    border-radius: 8px;
    background: var(--surface-3);
    user-select: all;
  }

  /* Étapes de création de la clé Steam (et de la connexion Xbox). */
  .steps {
    margin: 2px 0;
    padding-left: 20px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--muted);
  }

  .steps strong {
    color: var(--strong);
    font-weight: 600;
  }

  /* ─── Encadré de confiance (Comptes) ─── */

  .trust {
    display: flex;
    gap: 12px;
    padding: 14px 18px;
    border-radius: 14px;
    background: color-mix(in srgb, var(--success) 7%, transparent);
    border: 1px solid color-mix(in srgb, var(--success) 18%, transparent);
    color: var(--success-text);
  }

  .trust :global(svg) {
    flex-shrink: 0;
    margin-top: 2px;
  }

  .trust p {
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--text-3);
  }

  /* ─── Couleur d'accent ─── */

  .swatches {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .sw {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    transition:
      transform 0.2s,
      box-shadow 0.2s;
  }

  .sw:hover {
    transform: scale(1.1);
  }

  .sw.on {
    box-shadow:
      0 0 0 3px var(--bg),
      0 0 0 5px var(--strong);
  }

  /* Pastille personnalisée : l'<input type="color"> invisible la recouvre et ouvre le sélecteur. */
  .custom {
    position: relative;
    display: grid;
    place-items: center;
    cursor: pointer;
    color: #fff;
    background: conic-gradient(#f2556b, #f59e0b, #22c55e, #22b8f0, #7c6cff, #f2556b);
  }

  .custom input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    cursor: pointer;
  }

  .custom:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  /* ─── Fenêtre étroite : la navigation passe au-dessus, en ligne. ─── */

  @media (max-width: 860px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
      gap: 20px;
    }

    .subnav {
      position: static;
      flex-direction: row;
      overflow-x: auto;
      padding-bottom: 4px;
      scrollbar-width: none;
    }

    .subnav::-webkit-scrollbar {
      display: none;
    }

    .nav {
      flex-shrink: 0;
    }

    .nav.on::before {
      left: 12px;
      right: 12px;
      top: auto;
      bottom: 3px;
      width: auto;
      height: 2px;
    }

    .sub {
      padding-left: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .phead,
    .groups {
      animation: none;
    }
  }
</style>
