import type { StoreId } from './types';

export interface StoreMeta {
  label: string;
  color: string;
  launcher: string;
}

// Ordre = priorité de dédoublonnage et ordre d'affichage.
export const STORE_ORDER: StoreId[] = [
  'steam',
  'epic',
  'gog',
  'ubisoft',
  'ea',
  'battlenet',
  'riot',
  'rockstar',
  'xbox',
  'local',
  'manual'
];

export const STORES: Record<StoreId, StoreMeta> = {
  steam: { label: 'Steam', color: '#66c0f4', launcher: 'Steam' },
  epic: { label: 'Epic Games', color: 'var(--epic)', launcher: 'Epic Games Launcher' },
  gog: { label: 'GOG', color: '#c084fc', launcher: 'GOG Galaxy' },
  ubisoft: { label: 'Ubisoft Connect', color: '#60a5fa', launcher: 'Ubisoft Connect' },
  ea: { label: 'EA app', color: '#ff6b6b', launcher: 'EA app' },
  battlenet: { label: 'Battle.net', color: '#38a3ff', launcher: 'Battle.net' },
  xbox: { label: 'Xbox', color: '#4ade80', launcher: 'Xbox' },
  riot: { label: 'Riot Games', color: '#ff5c6c', launcher: 'Riot Client' },
  rockstar: { label: 'Rockstar Games', color: '#fcaf17', launcher: 'Rockstar Games Launcher' },
  local: { label: 'Local', color: '#f5a524', launcher: "l'exécutable du jeu" },
  manual: { label: 'Ajoutés', color: '#a78bfa', launcher: "l'exécutable du jeu" }
};

export const ACCENTS: { name: string; color: string }[] = [
  { name: 'Violet', color: '#7c6cff' },
  { name: 'Cyan', color: '#22b8f0' },
  { name: 'Corail', color: '#f2556b' },
  { name: 'Vert', color: '#22c55e' },
  { name: 'Ambre', color: '#f59e0b' }
];

// Page de téléchargement d'un launcher absent de ce poste (ouverte dans le navigateur).
export const LAUNCHER_DOWNLOAD: Partial<Record<StoreId, string>> = {
  steam: 'https://store.steampowered.com/about/',
  epic: 'https://store.epicgames.com/fr/download',
  gog: 'https://www.gog.com/fr/galaxy',
  ubisoft: 'https://www.ubisoft.com/fr-fr/ubisoft-connect/download',
  ea: 'https://www.ea.com/fr/ea-app',
  battlenet: 'https://download.battle.net/',
  rockstar: 'https://www.rockstargames.com/fr/downloads',
  riot: 'https://www.riotgames.com/fr',
  xbox: 'https://www.xbox.com/fr-FR/apps/xbox-app-for-pc'
};

/** Page de téléchargement d'un launcher sur ce système (sous Linux, Heroic remplace ceux d'Epic et de GOG). */
export function launcherDownload(store: StoreId, linux: boolean): string | undefined {
  return linux && (store === 'epic' || store === 'gog') ? 'https://heroicgameslauncher.com/downloads' : LAUNCHER_DOWNLOAD[store];
}

/** Stores dont Hangar sait ouvrir le launcher sur ce système (bouton des catégories). */
export function launcherOpenable(store: StoreId, mac: boolean, linux: boolean): boolean {
  // Linux : Epic et GOG passent par Heroic.
  if (linux) return ['steam', 'epic', 'gog'].includes(store);
  if (mac) return ['steam', 'epic', 'gog', 'battlenet'].includes(store);
  return store !== 'local' && store !== 'manual';
}
