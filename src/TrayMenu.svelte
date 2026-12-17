<script lang="ts">
  // Menu de l'icône (clic gauche) : petite fenêtre Hangar avec les jeux récents et une
  // recherche parmi les jeux installés. Elle se cache dès qu'elle perd le focus (géré par Rust).
  import { onMount } from 'svelte';
  import { api } from './lib/api';
  import Icon from './lib/components/Icon.svelte';
  import Logo from './lib/components/Logo.svelte';
  import { hue } from './lib/util/color';
  import { rank } from './lib/util/search';
  import type { TrayState } from './lib/types';

  let data = $state<TrayState>({ games: [], library: [], theme: 'dark', accent: '#7c6cff' });
  let list: HTMLDivElement;
  let input: HTMLInputElement;
  let query = $state('');
  const searching = $derived(query.trim() !== '');
  const results = $derived(searching ? rank(data.library, query, (g) => g.name).slice(0, 30) : []);
  const shown = $derived(searching ? results : data.games);

  async function refresh() {
    query = '';
    try {
      data = await api.trayState();
    } catch {
      /* état vide : seulement Ouvrir / Quitter */
    }
    const root = document.documentElement;
    const light = data.theme === 'light' || (data.theme === 'system' && matchMedia('(prefers-color-scheme: light)').matches);
    root.dataset.theme = light ? 'light' : 'dark';
    root.style.setProperty('--accent', data.accent);
    input?.focus();
  }

  const act = (action: string) => api.trayAction(action).catch(() => {});

  function onkeydown(e: KeyboardEvent) {
    const btns = [...list.querySelectorAll<HTMLElement>('input, button')];
    const i = btns.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'Escape') {
      e.preventDefault();
      if (searching) {
        query = '';
        input.focus();
      } else void act('hide');
    } else if (e.key === 'Enter' && document.activeElement === input) {
      // Entrée dans la recherche : lance le premier jeu de la liste.
      e.preventDefault();
      if (shown[0]) void act(`game:${shown[0].id}`);
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      btns[(i + 1) % btns.length]?.focus();
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      btns[(i - 1 + btns.length) % btns.length]?.focus();
    }
  }

  onMount(() => {
    void refresh();
    // La fenêtre est gardée cachée entre deux ouvertures : on relit le contenu à chaque fois.
    addEventListener('focus', refresh);
    return () => removeEventListener('focus', refresh);
  });
</script>

<svelte:window {onkeydown} />

<div class="menu" bind:this={list} role="menu" aria-label="Hangar">
  <header>
    <Logo size={22} />
    <span>Hangar</span>
  </header>

  <label class="search">
    <Icon name="search" size={15} stroke={1.9} />
    <span class="sr-only">Rechercher un jeu à lancer</span>
    <input
      bind:this={input}
      bind:value={query}
      type="text"
      spellcheck="false"
      autocomplete="off"
      placeholder="Rechercher un jeu"
    />
  </label>

  <p class="sec" aria-live="polite">
    {#if searching}{results.length ? (results.length > 1 ? `${results.length} résultats` : '1 résultat') : 'Résultats'}{:else}Jeux récents{/if}
  </p>
  <div class="games">
    {#each shown as g (g.id)}
      <button class="game" role="menuitem" onclick={() => act(`game:${g.id}`)}>
        <span class="cover" style:--h={hue(g.id)}>
          {#if g.cover}<img src={g.cover} alt="" />{:else}{g.name.slice(0, 1)}{/if}
        </span>
        <span class="name">{g.name}</span>
        <span class="play" aria-hidden="true"><Icon name="play" size={12} /></span>
      </button>
    {:else}
      <p class="none">{searching ? 'Aucun jeu installé ne correspond.' : "Aucun jeu lancé pour l'instant."}</p>
    {/each}
  </div>

  <div class="sep"></div>
  <button class="item" role="menuitem" onclick={() => act('show')}><Icon name="home" size={16} />Ouvrir Hangar</button>
  <button class="item quit" role="menuitem" onclick={() => act('quit')}><Icon name="x" size={16} />Quitter Hangar</button>
</div>

<style>
  :global(html),
  :global(body) {
    background: var(--bg);
    overflow: hidden;
  }

  .menu {
    height: 100vh;
    display: flex;
    flex-direction: column;
    padding: 10px 8px;
    border: 1px solid var(--border-3);
    background: rgb(var(--popover) / 1);
    color: var(--text);
    user-select: none;
  }

  header {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 4px 10px 10px;
    font-size: 15px;
    font-weight: 700;
    color: var(--strong);
  }

  .search {
    height: 36px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 9px;
    margin: 0 2px 8px;
    padding: 0 12px;
    border-radius: 10px;
    background: var(--surface-2);
    border: 1px solid var(--border-2);
    color: var(--muted);
    transition:
      border-color 0.2s,
      box-shadow 0.2s;
  }

  .search:focus-within {
    border-color: color-mix(in srgb, var(--accent) 60%, transparent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }

  .search input {
    flex: 1;
    min-width: 0;
    background: none;
    border: 0;
    outline: none;
    color: var(--strong);
    font-size: 13.5px;
    user-select: text;
  }

  .search input::placeholder {
    color: var(--muted);
  }

  .games {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  .sec {
    padding: 4px 10px 6px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 1px;
    text-transform: uppercase;
    color: var(--muted);
  }

  button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 11px;
    border-radius: 10px;
    text-align: left;
    color: var(--text-soft);
  }

  button:hover,
  button:focus-visible {
    background: var(--surface-3);
    color: var(--strong);
    outline: none;
  }

  .game {
    height: 52px;
    flex-shrink: 0;
    padding: 0 8px;
  }

  .cover {
    width: 28px;
    height: 40px;
    flex-shrink: 0;
    border-radius: 6px;
    overflow: hidden;
    display: grid;
    place-items: center;
    font-weight: 700;
    color: #fff;
    background: hsl(var(--h) 45% 32%);
  }

  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13.5px;
  }

  .play {
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: var(--muted);
  }

  .game:hover .play,
  .game:focus-visible .play {
    background: var(--accent);
    color: #fff;
  }

  .none {
    height: 52px;
    display: flex;
    align-items: center;
    padding: 0 10px;
    font-size: 13px;
    color: var(--muted);
  }

  .sep {
    height: 1px;
    margin: 8px 6px;
    background: var(--border-2);
  }

  .item {
    height: 38px;
    padding: 0 12px;
    font-size: 13.5px;
  }

  .quit:hover,
  .quit:focus-visible {
    color: var(--danger-text);
    background: rgba(229, 72, 77, 0.12);
  }
</style>
