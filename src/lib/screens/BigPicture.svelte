<script lang="ts">
  // Mode manette : tout Hangar en plein écran, sans souris ni clavier. Accueil, bibliothèque et
  // recherche ont leur propre écran (src/lib/couch/) ; la fiche d'un jeu, les amis, les profils, les
  // jeux web et les paramètres sont les écrans de l'app, agrandis et pilotés par stores/couch.
  import { onMount, tick } from 'svelte';
  import { api, setCouchPick } from '../api';
  import Icon from '../components/Icon.svelte';
  import Logo from '../components/Logo.svelte';
  import CouchHome from '../couch/CouchHome.svelte';
  import CouchKeyboard from '../couch/CouchKeyboard.svelte';
  import CouchLibrary from '../couch/CouchLibrary.svelte';
  import CouchMenu from '../couch/CouchMenu.svelte';
  import CouchPicker from '../couch/CouchPicker.svelte';
  import CouchSearch from '../couch/CouchSearch.svelte';
  import { switchList } from '../couch/lists';
  import { cloud } from '../stores/cloud.svelte';
  import { couch } from '../stores/couch.svelte';
  import { gamepad, type PadAction } from '../stores/gamepad.svelte';
  import { library } from '../stores/library.svelte';
  import { runner } from '../stores/runner.svelte';
  import { social } from '../stores/social.svelte';
  import { ui } from '../stores/ui.svelte';
  import Friends from './Friends.svelte';
  import GamePage from './GamePage.svelte';
  import Profile from './Profile.svelte';
  import Settings from './Settings.svelte';
  import WebGames from './WebGames.svelte';

  const game = $derived(ui.screen === 'game' ? library.get(ui.gameId) : undefined);
  let clock = $state(new Date());

  const tabs = $derived([
    { id: 'home', label: 'Accueil', open: () => ui.home() },
    { id: 'library', label: 'Bibliothèque', open: () => ui.libraryAll() },
    ...(cloud.status.connected ? [{ id: 'friends', label: 'Amis', open: () => social.openFriends() }] : []),
    ...(library.state.prefs.webGames ? [{ id: 'web', label: 'Jeux web', open: () => ui.webGames() }] : []),
    { id: 'settings', label: 'Paramètres', open: () => ui.settings() }
  ]);
  // Fiche ou profil : l'onglet d'où l'on vient reste allumé.
  const tab = $derived.by(() => {
    const known = (s: string | undefined) => tabs.find((t) => t.id === s)?.id;
    return known(ui.screen) ?? [...ui.history].reverse().map((p) => known(p.screen)).find(Boolean) ?? 'home';
  });

  function go(open: () => void) {
    couch.searching = couch.menu = false;
    open();
  }

  function switchTab(step: number) {
    const i = tabs.findIndex((t) => t.id === tab);
    go(tabs[(i + step + tabs.length) % tabs.length].open);
  }

  /** LT / RT : listes de la bibliothèque, sections des paramètres ; ailleurs la page défile. */
  function trigger(step: number) {
    if (couch.searching) return couch.scroll(step * 0.8, true);
    if (ui.screen === 'library') return switchList(step);
    const nav = ui.screen === 'settings' ? [...document.querySelectorAll<HTMLElement>('.couch-root .subnav button')] : [];
    if (!nav.length) return couch.scroll(step * 0.8, true);
    const i = nav.findIndex((b) => b.classList.contains('on'));
    const next = nav[(i + step + nav.length) % nav.length];
    next.click();
    couch.focus(next);
  }

  function act(a: PadAction) {
    if (a === 'guide') {
      if (!runner.launching) ui.closeBig(true);
      return;
    }
    if (couch.act(a)) return;
    if (a === 'lb' || a === 'rb') switchTab(a === 'lb' ? -1 : 1);
    else if (a === 'lt' || a === 'rt') trigger(a === 'lt' ? -1 : 1);
    void tick().then(() => couch.ensure());
  }

  // ─── Clavier ───

  const KEYS: Record<string, PadAction> = {
    ArrowLeft: 'left',
    ArrowRight: 'right',
    ArrowUp: 'up',
    ArrowDown: 'down',
    Escape: 'b',
    PageUp: 'lb',
    PageDown: 'rb'
  };

  function onkeydown(e: KeyboardEvent) {
    // Touches envoyées par le pilote, ou déjà prises par un menu, une liste, une fenêtre.
    if (!e.isTrusted || e.defaultPrevented) return;
    const a = KEYS[e.key];
    if (!a) return;
    const t = e.target;
    if (t instanceof HTMLTextAreaElement && a !== 'b') return;
    if (t instanceof HTMLInputElement && (a === 'left' || a === 'right')) return;
    if (t instanceof HTMLElement && t.role === 'application') return;
    e.preventDefault();
    act(a);
  }

  /** Clic sur l'aide du bas : le même geste que le bouton. */
  const hint = (a: PadAction) => (e: MouseEvent) => {
    e.preventDefault();
    act(a);
    couch.pad = false;
  };

  const chosen = $derived(library.get(couch.gameId));
  const aLabel = $derived.by(() => {
    if (couch.onText) return 'Écrire';
    if (couch.layer !== 'screen' || !couch.onTile || !chosen) return 'Choisir';
    if (chosen.notInstalled) return 'Installer';
    if (runner.isRunning(chosen.id)) return 'Revenir au jeu';
    return ui.screen === 'library' && ui.updates && chosen.updatePending ? 'Mettre à jour' : 'Jouer';
  });
  const atHome = $derived(ui.screen === 'home' && !couch.searching);
  const favGame = $derived(couch.gameId ?? (ui.screen === 'game' ? ui.gameId : null));

  onMount(() => {
    couch.reset();
    couch.pad = true;
    // Ouvert depuis les Paramètres : on commence par l'accueil. Ailleurs, on garde l'écran en cours.
    if (ui.screen === 'settings') ui.home();
    ui.menu = null;

    const off = gamepad.listen(act);
    gamepad.onStick = (x, y, dt) => !couch.field && couch.stick(x, y, dt);
    setCouchPick((kind) => couch.pick(kind));

    // Vu du canapé : l'interface est dessinée pour 800 px de haut, puis agrandie à l'écran.
    const zoom = Math.max(1, Math.min(3, screen.height / 800));
    let gone = false;
    api.win
      .setFullscreen(true)
      // Quitté avant la fin du passage en plein écran : le zoom reste à 1.
      .then(() => (gone ? undefined : api.win.setZoom(zoom)))
      .catch(() => {});

    const track = (e: FocusEvent) => couch.track(e.target as Element);
    const move = (e: PointerEvent) => {
      // Un défilement sous un curseur immobile envoie des mouvements nuls : ignorés.
      if (e.pointerType === 'mouse' && (e.movementX || e.movementY)) couch.pad = false;
    };
    // Avatar, bannière : le champ « fichier » de la page passe par l'explorateur du mode manette.
    const file = (e: MouseEvent) => {
      if (!(e.target instanceof HTMLInputElement) || e.target.type !== 'file') return;
      e.preventDefault();
      void couch.fill(e.target);
    };
    addEventListener('focusin', track);
    addEventListener('pointermove', move, true);
    addEventListener('click', file, true);
    const watch = setInterval(() => couch.ensure(), 200);
    const time = setInterval(() => (clock = new Date()), 10_000);
    void tick().then(() => couch.ensure());

    return () => {
      gone = true;
      off();
      gamepad.onStick = null;
      setCouchPick(null);
      couch.reset();
      removeEventListener('focusin', track);
      removeEventListener('pointermove', move, true);
      removeEventListener('click', file, true);
      clearInterval(watch);
      clearInterval(time);
      document.documentElement.classList.remove('couch', 'couch-pad', 'couch-typing');
      api.win.setZoom(1).catch(() => {});
      api.win.setFullscreen(false).catch(() => {});
    };
  });

  // Styles du mode qui touchent aussi les fenêtres et menus posés par-dessus (base.css).
  $effect(() => {
    document.documentElement.classList.add('couch');
    document.documentElement.classList.toggle('couch-pad', couch.pad);
    document.documentElement.classList.toggle('couch-typing', !!couch.field);
  });
</script>

<!-- Clavier écouté sur la fenêtre : il marche même si le focus sort de l'écran. -->
<svelte:window {onkeydown} />

<div class="couch-root" role="dialog" aria-modal="true" aria-label="Mode manette" tabindex="-1">
  <header class:over={!!game && !couch.searching} class:solid={!!game && !couch.searching && ui.pageScrolled}>
    <span class="brand"><Logo size={30} /></span>
    <nav aria-label="Onglets" data-pad-skip>
      <span class="key" aria-hidden="true">LB</span>
      {#each tabs as t (t.id)}
        {@const on = tab === t.id && !couch.searching}
        <button class:on aria-current={on ? 'page' : undefined} tabindex="-1" onclick={() => go(t.open)}
          >{t.label}{#if t.id === 'friends' && social.badge}<span class="badge num">{social.badge}</span>{/if}</button
        >
      {/each}
      <span class="key" aria-hidden="true">RB</span>
    </nav>
    <button class="ibtn" class:on={couch.searching} aria-label="Rechercher" onclick={() => go(() => (couch.searching = true))}
      ><Icon name="search" size={20} stroke={2} /></button
    >
    <button class="ibtn" aria-label="Menu Hangar" onclick={() => (couch.menu = true)}><Icon name="list" size={20} stroke={2} /></button>
    <span class="clock num">{clock.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}</span>
  </header>

  <div class="body">
    {#if couch.searching}
      <CouchSearch />
    {:else if ui.screen === 'home'}
      <CouchHome />
    {:else if ui.screen === 'library'}
      <CouchLibrary />
    {:else}
      {#key ui.navKey}
        {#if game}
          <GamePage {game} />
        {:else if ui.screen === 'web'}
          <WebGames />
        {:else if ui.screen === 'settings'}
          <Settings />
        {:else if ui.screen === 'friends'}
          <Friends />
        {:else if ui.screen === 'profile' && ui.profileId}
          <Profile id={ui.profileId} />
        {/if}
      {/key}
    {/if}
  </div>

  {#if couch.menu}<CouchMenu />{/if}
</div>

{#if !runner.launching && !couch.field}
  <!-- Au-dessus des fenêtres et des menus : l'aide suit ce que les boutons font à cet instant. -->
  <div class="hints" class:over={couch.layer !== 'screen'} aria-hidden="true" data-pad-skip>
    {#if couch.layer === 'screen'}
      <button tabindex="-1" onmousedown={(e) => e.preventDefault()} onclick={hint('select')}><b class="k">⧉</b>{couch.notice?.action?.label ?? 'Menu'}</button>
      <button tabindex="-1" onmousedown={(e) => e.preventDefault()} onclick={hint('start')}><b class="k">☰</b>Options</button>
      <span class="grow"></span>
      {#if favGame}
        <button tabindex="-1" onmousedown={(e) => e.preventDefault()} onclick={hint('y')}
          ><b class="y">Y</b>{library.isFav(favGame) ? 'Retirer des favoris' : 'Favori'}</button
        >
      {/if}
      {#if chosen}<button tabindex="-1" onmousedown={(e) => e.preventDefault()} onclick={hint('x')}><b class="x">X</b>Fiche du jeu</button>{/if}
    {:else}
      <span class="grow"></span>
    {/if}
    <button tabindex="-1" onmousedown={(e) => e.preventDefault()} onclick={hint('b')}
      ><b class="b">B</b>{couch.layer === 'picker' ? 'Retour' : couch.layer !== 'screen' ? 'Fermer' : atHome ? 'Menu' : 'Retour'}</button
    >
    <button tabindex="-1" onmousedown={(e) => e.preventDefault()} onclick={hint('a')}><b class="a">A</b>{aLabel}</button>
  </div>
{/if}

{#if couch.picker}<CouchPicker kind={couch.picker.kind} done={couch.picker.done} />{/if}
{#if couch.field}{#key couch.field}<CouchKeyboard field={couch.field} />{/key}{/if}

<style>
  .couch-root {
    position: fixed;
    inset: 0;
    /* Sous l'écran de lancement (60), les fenêtres, les menus et les messages. */
    z-index: 55;
    display: flex;
    flex-direction: column;
    padding-bottom: 54px;
    background: var(--bg);
    color: var(--text);
    overflow: hidden;
    outline: none;
  }

  header {
    position: relative;
    z-index: 10;
    flex: none;
    height: 72px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 56px;
    transition: background 0.2s;
  }

  header.solid {
    background: var(--bg);
  }

  /* Bannière claire sous l'en-tête : les onglets restent lisibles. */
  header.over::before {
    content: '';
    position: absolute;
    inset: 0 0 -40px;
    z-index: -1;
    background: linear-gradient(180deg, rgb(var(--glass) / 0.8), transparent);
    pointer-events: none;
  }

  .brand {
    display: grid;
    margin-right: 18px;
  }

  nav {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 4px;
  }

  nav button {
    height: 42px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 16px;
    border-radius: 12px;
    font-size: 17px;
    font-weight: 600;
    color: var(--text-2);
  }

  nav button:hover {
    color: var(--strong);
  }

  nav button.on {
    background: var(--strong);
    color: var(--bg);
  }

  .key {
    margin: 0 8px;
    padding: 3px 7px;
    border-radius: 6px;
    border: 1px solid var(--border-3);
    font-size: 11px;
    font-weight: 700;
    color: var(--text-3);
  }

  .badge {
    min-width: 21px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--accent);
    color: #fff;
    font-size: 12px;
    text-align: center;
  }

  .ibtn {
    width: 44px;
    height: 44px;
    background: rgb(var(--glass) / 0.45);
    color: var(--text);
  }

  .ibtn.on {
    color: var(--bg);
    background: var(--strong);
  }

  .clock {
    margin-left: 12px;
    font-size: 18px;
    font-weight: 600;
  }

  .body {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  /* Écrans de l'app : les marges du mode manette. */
  .body :global(.screen.page) {
    min-height: 0;
    padding-left: 56px;
    padding-right: 56px;
    scrollbar-width: none;
  }

  /* Fiche d'un jeu : la bannière passe sous l'en-tête. */
  .body :global(.screen.page:has(> .banner)) {
    margin-top: -72px;
  }

  .body :global(.screen.page > .banner) {
    margin-left: -56px;
    margin-right: -56px;
  }

  .hints {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    /* Au-dessus des fenêtres (80) et des menus (90). */
    z-index: 96;
    height: 54px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 44px;
    font-size: 14.5px;
    color: var(--text-2);
  }

  .hints.over {
    pointer-events: none;
  }

  .hints button {
    height: 38px;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 12px;
    border-radius: 10px;
    color: inherit;
    pointer-events: auto;
  }

  .hints button:hover {
    color: var(--strong);
  }

  .grow {
    flex: 1;
  }

  b {
    width: 25px;
    height: 25px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    font-size: 13px;
    color: #fff;
  }

  .a {
    background: #2b8a3e;
  }
  .b {
    background: #c92a2a;
  }
  .x {
    background: #1971c2;
  }
  .y {
    background: #b47d00;
  }
  .k {
    background: var(--surface-4);
    color: var(--text);
  }
</style>
