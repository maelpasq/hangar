<script lang="ts">
  // Mode manette : nom et état du jeu choisi, au-dessus des jaquettes.
  import StoreLogo from '../components/StoreLogo.svelte';
  import { STORES } from '../stores-meta';
  import { library } from '../stores/library.svelte';
  import { runner } from '../stores/runner.svelte';
  import type { Game } from '../types';
  import { hoursLabel, relativeDay } from '../util/format';

  let { game, small = false }: { game: Game; small?: boolean } = $props();

  const t = $derived(library.totals(game.id));
  const genre = $derived(library.genre(game));
  const line = $derived(
    [
      STORES[game.store].label,
      small ? null : genre,
      ...(runner.isRunning(game.id)
        ? []
        : game.elsewhere
          ? ['Sur un autre PC']
          : game.notInstalled
            ? ['À installer']
            : [`${hoursLabel(t.playMs)} de jeu`, t.lastPlayed ? relativeDay(t.lastPlayed).toLowerCase() : null])
    ]
      .filter(Boolean)
      .join(' · ')
  );
</script>

<div class="info" class:small>
  <h1>{library.name(game)}</h1>
  <p>
    <StoreLogo store={game.store} size={small ? 15 : 17} />
    <span>{line}</span>
    {#if runner.isRunning(game.id)}
      <span class="live num">En jeu · {runner.elapsed(game.id)}</span>
    {/if}
  </p>
</div>

<style>
  .info {
    min-width: 0;
  }

  h1 {
    font-size: 46px;
    line-height: 1.04;
    font-weight: 800;
    letter-spacing: -1.4px;
    text-wrap: balance;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    padding-bottom: 0.08em;
  }

  p {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-top: 10px;
    font-size: 16px;
    color: var(--text-2);
    white-space: nowrap;
  }

  .small h1 {
    font-size: 26px;
    letter-spacing: -0.6px;
    -webkit-line-clamp: 1;
    line-clamp: 1;
  }

  .small p {
    margin-top: 4px;
    font-size: 14px;
  }

  .live {
    margin-left: 6px;
    color: var(--success-text);
    font-weight: 650;
  }
</style>
