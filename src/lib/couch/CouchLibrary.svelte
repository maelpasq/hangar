<script lang="ts">
  // Bibliothèque du mode manette : listes (LT / RT), tri, filtres et grille de grandes jaquettes.
  import { tick } from 'svelte';
  import { openLauncher } from '../actions';
  import Dropdown from '../components/Dropdown.svelte';
  import Icon from '../components/Icon.svelte';
  import StoreLogo from '../components/StoreLogo.svelte';
  import { contextMenu } from '../menus';
  import { STORES, launcherOpenable } from '../stores-meta';
  import { couch } from '../stores/couch.svelte';
  import { library } from '../stores/library.svelte';
  import { ui } from '../stores/ui.svelte';
  import type { Game, SortKey } from '../types';
  import { plural } from '../util/format';
  import { isLinux, isMac } from '../util/platform';
  import CouchInfo from './CouchInfo.svelte';
  import CouchTile from './CouchTile.svelte';
  import { couchLists, currentList } from './lists';

  type PlayFilter = 'all' | 'never' | 'lt10' | 'gt10';

  const lists = $derived(couchLists());
  const list = $derived(lists.find((l) => l.id === currentList()) ?? lists[0]);
  const coll = $derived(library.collection(ui.collection));

  let genre = $state('');
  let play = $state<PlayFilter>('all');
  const genres = $derived(
    [...new Set(list.games.map((g) => library.genre(g)).filter((x): x is string => !!x))].sort((a, b) => a.localeCompare(b, 'fr'))
  );
  // Un genre absent de la liste ouverte ne la vide pas.
  const genreOn = $derived(genres.includes(genre) ? genre : '');
  const playOn = $derived(ui.toInstall ? 'all' : play);

  function playOk(g: Game): boolean {
    const t = library.totals(g.id);
    const h = t.playMs / 3_600_000;
    if (playOn === 'never') return !t.playMs && !t.launches;
    if (playOn === 'lt10') return h > 0 && h < 10;
    return playOn === 'all' || h >= 10;
  }

  const sort = $derived(library.state.sort);
  const games = $derived.by(() => {
    const name = (a: Game, b: Game) => library.name(a).localeCompare(library.name(b), 'fr');
    const by = (f: (g: Game) => number) => (a: Game, b: Game) => f(b) - f(a) || name(a, b);
    return list.games
      .filter((g) => (!genreOn || library.genre(g) === genreOn) && playOk(g))
      .sort(sort === 'az' ? name : by((g) => (sort === 'hours' ? library.totals(g.id).playMs : library.totals(g.id).lastPlayed)));
  });
  const game = $derived(library.get(couch.gameId) ?? games[0]);

  const setSort = (s: SortKey) => {
    library.state.sort = s;
    library.save();
  };

  // La liste ouverte reste visible dans la barre.
  let strip = $state<HTMLElement>();
  let box = $state<HTMLElement>();
  $effect(() => {
    void list.id;
    void tick().then(() => {
      strip?.querySelector('.on')?.scrollIntoView({ inline: 'center', block: 'nearest' });
      // Collection tout juste créée : la fenêtre a rendu le focus à son bouton, resté au bout de la barre.
      requestAnimationFrame(() => {
        const first = box?.querySelector<HTMLElement>('.btn[data-first]');
        if (first && couch.pad && (document.activeElement as HTMLElement | null)?.dataset.key === 'new') couch.focus(first);
      });
    });
  });

  // « Renommer » du menu d'une collection.
  let renaming = $state(false);
  let newName = $state('');
  $effect(() => {
    if (!coll || ui.renameCollection !== coll.id) return;
    ui.renameCollection = null;
    newName = coll.name;
    renaming = true;
  });
  function rename(e: Event) {
    e.preventDefault();
    if (coll && newName.trim()) library.renameCollection(coll.id, newName);
    renaming = false;
  }
</script>

<div class="lib" bind:this={box}>
  <div class="lists" role="group" aria-label="Listes" bind:this={strip} data-zone>
    <span class="pad" aria-hidden="true">LT</span>
    {#each lists as l (l.id)}
      <button
        class:on={l.id === list.id}
        aria-pressed={l.id === list.id}
        data-key={l.id}
        onclick={l.open}
        {@attach contextMenu(() => ({ label: l.label, items: l.menu }))}
        >{#if l.store}<StoreLogo store={l.store} size={15} />{:else if l.icon}<Icon name={l.icon} size={15} />{/if}{l.label}<span class="n num"
          >{l.games.length}</span
        ></button
      >
    {/each}
    <button data-key="new" onclick={() => (ui.modal = { kind: 'collectionEdit' })}><Icon name="plus" size={15} stroke={2} />Nouvelle collection</button>
    <span class="pad" aria-hidden="true">RT</span>
  </div>

  <div class="bar" data-zone>
    <div class="who">
      {#if renaming}
        <form onsubmit={rename}>
          <label class="sr-only" for="couch-coll">Nom de la collection</label>
          <input id="couch-coll" class="field" bind:value={newName} maxlength="60" data-first />
          <button class="btn primary" type="submit">Enregistrer</button>
          <button class="btn" type="button" onclick={() => (renaming = false)}>Annuler</button>
        </form>
      {:else if game}
        <CouchInfo {game} small />
      {/if}
    </div>
    {#if coll}
      <button class="btn" data-first={games.length ? undefined : true} onclick={() => (ui.modal = { kind: 'collectionEdit', collectionId: coll.id })}
        ><Icon name="plus" size={15} stroke={2} />Ajouter des jeux</button
      >
    {:else if list.store && launcherOpenable(list.store, isMac, isLinux)}
      <button class="btn" onclick={() => list.store && openLauncher(list.store)}
        ><Icon name="external" size={15} />Ouvrir {STORES[list.store].launcher}</button
      >
    {/if}
    {#if genres.length}
      <Dropdown label="Genre" bind:value={() => genreOn, (v) => (genre = v)} options={[{ value: '', label: 'Tous les genres' }, ...genres.map((g) => ({ value: g, label: g }))]} />
    {/if}
    {#if !ui.toInstall}
      <Dropdown
        label="Temps de jeu"
        bind:value={play}
        options={[
          { value: 'all', label: 'Tout temps de jeu' },
          { value: 'never', label: 'Jamais joué' },
          { value: 'lt10', label: 'Moins de 10 h' },
          { value: 'gt10', label: '10 h et plus' }
        ]}
      />
    {/if}
    <Dropdown
      label="Trier"
      bind:value={() => sort, setSort}
      options={[
        { value: 'recent', label: 'Récents' },
        { value: 'az', label: 'A-Z' },
        { value: 'hours', label: 'Temps de jeu' }
      ]}
    />
  </div>

  {#key list.id}
    <div class="grid">
      {#each games as g, i (g.id)}
        <CouchTile game={g} eager={i < 16} first={i === 0} />
      {:else}
        <div class="empty">
          <strong>Aucun jeu ici</strong>
          {#if list.games.length}
            <span>Aucun jeu ne correspond à ces filtres.</span>
            <button class="btn" onclick={() => ((genre = ''), (play = 'all'))}>Retirer les filtres</button>
          {:else if coll}
            <span>Cette collection attend ses premiers jeux.</span>
          {:else}
            <span>{plural(library.visible.length, 'jeu', 'jeux')} dans les autres listes.</span>
          {/if}
        </div>
      {/each}
    </div>
  {/key}
</div>

<style>
  .lib {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .lists {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 56px;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .lists button {
    flex: none;
    height: 38px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 14px;
    border-radius: 11px;
    font-size: 14.5px;
    font-weight: 550;
    color: var(--text-3);
    white-space: nowrap;
    scroll-margin: 0 80px;
  }

  .lists button.on {
    background: var(--surface-4);
    color: var(--strong);
  }

  .n {
    font-size: 12.5px;
    color: var(--muted);
  }

  .pad {
    flex: none;
    padding: 3px 7px;
    border-radius: 6px;
    border: 1px solid var(--border-3);
    font-size: 11px;
    font-weight: 700;
    color: var(--muted);
  }

  .bar {
    position: relative;
    z-index: 5;
    flex: none;
    min-height: 74px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 56px;
  }

  .who {
    flex: 1;
    min-width: 0;
  }

  .who form {
    display: flex;
    gap: 8px;
  }

  .field {
    width: 280px;
    height: 38px;
    padding: 0 13px;
    border-radius: 11px;
    border: 1px solid var(--border-3);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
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

  .empty {
    grid-column: 1 / -1;
  }
</style>
