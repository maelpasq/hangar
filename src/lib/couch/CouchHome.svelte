<script lang="ts">
  // Accueil du mode manette : le jeu choisi en grand, puis des rangées de jaquettes.
  import { art } from '../art.svelte';
  import BlurImage from '../components/BlurImage.svelte';
  import Icon, { type IconName } from '../components/Icon.svelte';
  import { couch } from '../stores/couch.svelte';
  import { library } from '../stores/library.svelte';
  import { runner } from '../stores/runner.svelte';
  import { ui } from '../stores/ui.svelte';
  import { generatedBackground } from '../util/color';
  import type { Game } from '../types';
  import CouchInfo from './CouchInfo.svelte';
  import CouchTile from './CouchTile.svelte';

  const MAX = 16;
  const by = (f: (g: Game) => number) => library.installed.filter((g) => f(g) > 0).sort((a, b) => f(b) - f(a));

  // Un jeu en cours passe en tête, pour y revenir d'un seul bouton.
  const recent = $derived(
    by((g) => (runner.isRunning(g.id) ? Infinity : library.totals(g.id).lastPlayed))
      .sort((a, b) => Number(runner.isRunning(b.id)) - Number(runner.isRunning(a.id)))
      .slice(0, MAX)
  );
  const rows = $derived(
    [
      { id: 'recent', label: 'Reprendre', games: recent },
      { id: 'favorites', label: 'Favoris', games: library.favorites.slice(0, MAX) },
      { id: 'updates', label: 'À mettre à jour', games: library.updates.slice(0, MAX) },
      { id: 'top', label: 'Les plus joués', games: by((g) => library.totals(g.id).playMs).slice(0, MAX) },
      { id: 'all', label: 'Ta bibliothèque', games: recent.length ? [] : library.installed.slice(0, MAX) }
    ].filter((r) => r.games.length)
  );

  const links: { label: string; icon: IconName; run: () => void }[] = [
    { label: 'Toute la bibliothèque', icon: 'grid', run: () => ui.libraryAll() },
    { label: 'Rechercher', icon: 'search', run: () => (couch.searching = true) },
    { label: 'Ajouter un jeu', icon: 'plus', run: () => (ui.modal = { kind: 'add' }) }
  ];

  // Dernière jaquette choisie, gardée quand le focus passe sur un bouton ou une fenêtre.
  let picked = $state<string | null>(null);
  $effect(() => {
    if (couch.gameId) picked = couch.gameId;
  });
  const game = $derived(library.get(picked) ?? rows[0]?.games[0]);

  // Fond du jeu : après une courte pause, pour ne pas charger chaque bannière survolée.
  // Ni bannière ni jaquette : le dégradé de sa jaquette générée.
  let backdrop = $state<{ src: string; kind: 'hero' | 'cover' | 'color' } | null>(null);
  $effect(() => {
    if (!game) return;
    const hero = art.hero(game);
    const cover = art.cover(game);
    if (!hero && (hero === undefined || cover === undefined)) return;
    const next = hero
      ? ({ src: hero, kind: 'hero' } as const)
      : cover
        ? ({ src: cover.src, kind: 'cover' } as const)
        : ({ src: generatedBackground(game.id, art.tint(game)), kind: 'color' } as const);
    const t = setTimeout(() => (backdrop = next), 160);
    return () => clearTimeout(t);
  });
</script>

<div class="home">
  <div class="art" aria-hidden="true">
    {#if backdrop}
      {#key backdrop.src}
        {#if backdrop.kind === 'hero'}<img src={backdrop.src} alt="" />
        {:else if backdrop.kind === 'cover'}<BlurImage src={backdrop.src} size={48} brightness={0.8} />
        {:else}<div class="color" style:background={backdrop.src}></div>{/if}
      {/key}
    {/if}
  </div>

  {#if game}
    <div class="lead" aria-live="polite"><CouchInfo {game} /></div>
    <div class="rows">
      {#each rows as r, ri (r.id)}
        <section data-row aria-label={r.label}>
          <h2>{r.label}</h2>
          <div class="strip">
            {#each r.games as g, i (g.id)}
              <div class="cell"><CouchTile game={g} eager={ri < 2 && i < 9} first={ri === 0 && i === 0} /></div>
            {/each}
          </div>
        </section>
      {/each}
      <div class="links">
        {#each links as l (l.label)}
          <button class="btn" onclick={l.run}><Icon name={l.icon} size={17} />{l.label}</button>
        {/each}
      </div>
    </div>
  {:else}
    <div class="empty">
      {#if library.scanning || !library.ready}
        <Icon name="refresh" size={30} class="spin" />
        <strong>Recherche de tes jeux…</strong>
        <span>Hangar parcourt tes launchers, ça ne prend que quelques secondes.</span>
      {:else}
        <strong>Ta bibliothèque est vide</strong>
        <span>Aucun jeu n'a été trouvé. Ajoute un jeu ou un dossier de jeux.</span>
        <button class="btn primary" onclick={() => (ui.modal = { kind: 'add' })}><Icon name="plus" size={16} stroke={2} />Ajouter un jeu</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .home {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    /* La bannière passe sous l'en-tête. */
    margin-top: -72px;
    padding-top: 72px;
  }

  .art {
    position: absolute;
    top: 0;
    right: 0;
    width: 76%;
    height: 68%;
    overflow: hidden;
    mask-image: linear-gradient(90deg, transparent, #000 55%), linear-gradient(180deg, #000 45%, transparent);
    mask-composite: intersect;
  }

  .art img,
  .art :global(canvas) {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    animation: artIn 0.45s ease both;
  }

  .color {
    position: absolute;
    inset: 0;
    opacity: 0.45;
  }

  @keyframes artIn {
    from {
      opacity: 0;
    }
  }

  .lead {
    position: relative;
    flex: none;
    width: min(620px, 56%);
    height: 22vh;
    min-height: 150px;
    padding: 0 0 22px 56px;
    display: flex;
    align-items: flex-end;
  }

  .rows {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    padding-bottom: 16px;
  }

  section {
    padding-top: 8px;
  }

  h2 {
    padding: 0 56px;
    font-size: 18px;
    font-weight: 700;
    letter-spacing: -0.2px;
  }

  .strip {
    position: relative;
    display: flex;
    gap: 20px;
    padding: 16px 56px 24px;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .cell {
    flex: none;
    width: 168px;
  }

  .links {
    display: flex;
    gap: 12px;
    padding: 12px 56px 20px;
  }

  .links .btn {
    height: 48px;
    padding: 0 20px;
    font-size: 15px;
  }

  .empty {
    flex: 1;
    justify-content: center;
  }

  @media (prefers-reduced-motion: reduce) {
    .art img,
    .art :global(canvas) {
      animation: none;
    }
  }
</style>
