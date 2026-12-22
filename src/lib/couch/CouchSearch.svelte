<script lang="ts">
  // Recherche du mode manette : le champ, le clavier à l'écran, et les jaquettes trouvées.
  import { onMount } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import { couch } from '../stores/couch.svelte';
  import { library } from '../stores/library.svelte';
  import { formatNumber, plural } from '../util/format';
  import { rank } from '../util/search';
  import CouchTile from './CouchTile.svelte';

  let query = $state('');
  let input: HTMLInputElement;

  const found = $derived(query.trim() ? rank(library.visible, query, (g) => library.name(g)).slice(0, 60) : []);

  onMount(() => {
    if (couch.pad) couch.write(input);
    else input.focus();
  });
</script>

<div class="search">
  <label class="box">
    <Icon name="search" size={22} stroke={2} />
    <span class="sr-only">Rechercher un jeu</span>
    <input
      bind:this={input}
      bind:value={query}
      type="text"
      autocomplete="off"
      spellcheck="false"
      data-first
      placeholder="Rechercher parmi {formatNumber(library.visible.length)} jeux"
    />
    {#if found.length}<span class="n num">{plural(found.length, 'jeu trouvé', 'jeux trouvés')}</span>{/if}
  </label>
  {#if query.trim() && !found.length}
    <p>Aucun jeu ne porte ce nom.</p>
  {/if}
  <div class="grid">
    {#each found as g (g.id)}<CouchTile game={g} eager />{/each}
  </div>
</div>

<style>
  .search {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding-top: 8px;
  }

  .box {
    flex: none;
    height: 60px;
    margin: 4px 56px 8px;
    padding: 0 20px;
    display: flex;
    align-items: center;
    gap: 14px;
    border-radius: 16px;
    background: var(--surface-3);
    color: var(--muted);
  }

  .box:focus-within {
    box-shadow: 0 0 0 3px var(--accent);
  }

  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: none !important;
    background: none;
    color: var(--strong);
    font: inherit;
    font-size: 21px;
  }

  .n {
    font-size: 14px;
  }

  p {
    padding: 20px 56px;
    color: var(--text-3);
    font-size: 16px;
  }

  .grid {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(158px, 1fr));
    grid-auto-rows: max-content;
    align-content: start;
    gap: 22px 20px;
    padding: 14px 56px 36px;
  }
</style>
