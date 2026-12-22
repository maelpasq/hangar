<script lang="ts">
  // Jaquette du mode manette : A lance (ou installe, met à jour, ramène au jeu), Start ouvre son menu.
  import { updateGame } from '../actions';
  import Cover from '../components/Cover.svelte';
  import Icon from '../components/Icon.svelte';
  import { contextMenu } from '../menus';
  import { couch } from '../stores/couch.svelte';
  import { library } from '../stores/library.svelte';
  import { runner } from '../stores/runner.svelte';
  import { ui } from '../stores/ui.svelte';
  import { api } from '../api';
  import type { Game } from '../types';

  let { game, eager = false, first = false }: { game: Game; eager?: boolean; first?: boolean } = $props();

  const name = $derived(library.name(game));
  const live = $derived(runner.isRunning(game.id));
  const busy = $derived(runner.busyLabel(game.id));
  const update = $derived(ui.screen === 'library' && ui.updates && !game.notInstalled && !!game.updatePending);

  function go() {
    if (update) return void updateGame(game.id);
    // Un jeu lancé d'ici : quitter ensuite le mode manette laisse Hangar à l'écran.
    api.padBack(false).catch(() => {});
    void runner.play(game.id);
  }
</script>

<button
  class="ctile"
  class:dim={game.notInstalled && !ui.toInstall}
  class:playing={live}
  data-game={game.id}
  data-key={game.id}
  data-first={first ? '' : undefined}
  aria-label="{name}{game.notInstalled ? ', à installer' : ''}{live ? `, en jeu depuis ${runner.elapsed(game.id)}` : ''}"
  onpointermove={(e) => {
    if (!couch.pad && document.activeElement !== e.currentTarget && !couch.field) e.currentTarget.focus({ preventScroll: true });
  }}
  onclick={go}
  {@attach contextMenu(() => ({ gameId: game.id }))}
>
  <Cover {game} fontSize={18} {eager} />
  {#if library.isFav(game.id)}<span class="fav" aria-hidden="true"><Icon name="star" size={15} /></span>{/if}
  {#if live}
    <span class="tag num" aria-hidden="true"><span class="pulse dotg"></span>En jeu · {runner.elapsed(game.id)}</span>
  {:else if busy}
    <span class="tag num" aria-hidden="true"><Icon name="download" size={13} stroke={2.2} />{busy}</span>
  {:else if game.updatePending && !game.notInstalled}
    <span class="tag" aria-hidden="true"><Icon name="refresh" size={13} stroke={2.2} />Mise à jour</span>
  {/if}
</button>

<style>
  .ctile {
    position: relative;
    display: block;
    width: 100%;
    border-radius: 14px;
    overflow: hidden;
    background: var(--cover-bg);
    scroll-margin: 26px 20px 30px;
    transition:
      transform 0.18s var(--ease),
      box-shadow 0.18s;
  }

  /* Hauteur 2:3 par le remplissage : aspect-ratio seul ne dimensionne pas les rangées de la grille. */
  .ctile::before {
    content: '';
    display: block;
    padding-top: 150%;
  }

  .ctile :global(.img) {
    position: absolute;
    inset: 0;
  }

  .ctile.dim :global(.img) {
    opacity: 0.5;
  }

  .ctile:focus {
    transform: scale(1.06);
    outline: none;
    box-shadow:
      0 0 0 3px var(--bg),
      0 0 0 6px var(--accent),
      0 18px 40px rgb(0 0 0 / 0.45);
    z-index: 1;
  }

  .ctile.dim:focus :global(.img) {
    opacity: 1;
  }

  .fav {
    position: absolute;
    top: 9px;
    right: 9px;
    color: var(--star);
    filter: drop-shadow(0 1px 3px rgb(0 0 0 / 0.6));
  }

  .playing::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 3px var(--success);
    pointer-events: none;
  }

  .tag {
    position: absolute;
    left: 8px;
    bottom: 8px;
    max-width: calc(100% - 16px);
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 9px;
    border-radius: 999px;
    background: rgb(0 0 0 / 0.74);
    color: #fff;
    font-size: 12px;
    font-weight: 650;
    white-space: nowrap;
  }

  .dotg {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--success);
    flex-shrink: 0;
  }

  @media (prefers-reduced-motion: reduce) {
    .ctile {
      transition: none;
    }
  }
</style>
