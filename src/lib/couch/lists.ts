// Listes de la bibliothèque en mode manette (LT / RT) : tous les jeux, favoris, collections, stores...

import type { IconName } from '../components/Icon.svelte';
import { collectionItems, navItems, storeItems } from '../menus';
import { STORES } from '../stores-meta';
import { library, presentStores } from '../stores/library.svelte';
import { ui, type MenuItem } from '../stores/ui.svelte';
import type { Game, StoreId } from '../types';

export interface CouchList {
  id: string;
  label: string;
  icon?: IconName;
  store?: StoreId;
  games: Game[];
  open: () => void;
  menu: () => MenuItem[];
}

export function couchLists(): CouchList[] {
  const nav = (key: string) => () => navItems(key) ?? [];
  const lists: CouchList[] = [
    { id: 'all', label: 'Tous les jeux', icon: 'grid', games: library.installed, open: () => ui.libraryAll(), menu: nav('library') },
    { id: 'favorites', label: 'Favoris', icon: 'star', games: library.favorites, open: () => ui.favorites(), menu: nav('favorites') },
    { id: 'updates', label: 'Mises à jour', icon: 'refresh', games: library.updates, open: () => ui.updatesList(), menu: nav('updates') },
    ...library.state.collections.map(
      (c): CouchList => ({
        id: `c:${c.id}`,
        label: c.name,
        icon: 'layers',
        games: library.inCollection(c.id),
        open: () => ui.collectionView(c.id),
        menu: () => collectionItems(c.id)
      })
    ),
    { id: 'toInstall', label: 'À installer', icon: 'download', games: library.toInstall, open: () => ui.toInstallList(), menu: nav('toInstall') },
    ...presentStores(library.counts).map(
      (s): CouchList => ({
        id: `s:${s}`,
        label: STORES[s].label,
        store: s,
        games: library.installed.filter((g) => g.store === s),
        open: () => ui.storeFilter(s),
        menu: () => storeItems(s)
      })
    )
  ];
  const now = currentList();
  // Vides cachées, sauf la liste affichée et les collections (à remplir).
  return lists.filter((l) => l.games.length || l.id === 'all' || l.id === now || l.id.startsWith('c:'));
}

export function currentList(): string {
  if (ui.favOnly) return 'favorites';
  if (ui.toInstall) return 'toInstall';
  if (ui.updates) return 'updates';
  if (ui.collection) return `c:${ui.collection}`;
  return ui.store === 'all' ? 'all' : `s:${ui.store}`;
}

/** Liste suivante ou précédente (RT / LT). */
export function switchList(step: number): void {
  const lists = couchLists();
  const i = lists.findIndex((l) => l.id === currentList());
  lists[(i + step + lists.length) % lists.length].open();
}
