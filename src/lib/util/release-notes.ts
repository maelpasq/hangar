// Notes de version montrées après une mise à jour de Hangar.
// Source : l'historique de docs/RELEASES.md, embarqué au build (aucun réseau).

import releasesMd from '../../../docs/RELEASES.md?raw';

export interface NotesSection {
  title: string;
  items: string[];
}

export interface ReleaseNotes {
  version: string;
  date: string;
  /** Phrase d'accroche (ou, pour les anciennes versions, toute la description). */
  intro: string;
  sections: NotesSection[];
  /** Vitrine illustrée en tête de la fenêtre (grosse mise à jour), posée dans l'entrée par une
   * ligne `<!-- vitrine: nom -->`, invisible dans la release GitHub. */
  spotlight?: string;
}

/** Numéro de version montré aux gens : un correctif `1.2.27+1` (semver, seule forme acceptée par
 * Tauri et sa mise à jour) devient `1.2.27.1`. */
export function displayVersion(v: string): string {
  return v.replace('+', '.');
}

/** Compare deux numéros de version x.y.z ou x.y.z.n (négatif si a < b). */
export function compareVersions(a: string, b: string): number {
  const pa = a.split('.').map((n) => parseInt(n, 10) || 0);
  const pb = b.split('.').map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

/** Lit les entrées « ### x.y.z - date » de la section Historique, de la plus récente à la plus ancienne. */
export function parseReleases(md: string): ReleaseNotes[] {
  const start = md.indexOf('\n## Historique');
  const body = start >= 0 ? md.slice(start) : md;
  const out: ReleaseNotes[] = [];
  let cur: ReleaseNotes | null = null;
  let section: NotesSection | null = null;
  for (const raw of body.split(/\r?\n/)) {
    const line = raw.trim();
    const head = /^###\s+(\d+(?:\.\d+)*)\s*-\s*(.+)$/.exec(line);
    if (head) {
      cur = { version: head[1], date: head[2].trim(), intro: '', sections: [] };
      section = null;
      out.push(cur);
    } else if (!cur || !line) {
      continue;
    } else if (/^<!--.*-->$/.test(line)) {
      const v = /^<!--\s*vitrine\s*:\s*([\w-]+)\s*-->$/.exec(line);
      if (v) cur.spotlight = v[1];
    } else if (line.startsWith('## ')) {
      // Fin de l'historique (la section « Correctifs » qui suit n'a pas de notes à montrer).
      break;
    } else if (line.startsWith('#### ')) {
      section = { title: line.slice(5).trim(), items: [] };
      cur.sections.push(section);
    } else if (/^[-*]\s+/.test(line)) {
      const item = line.replace(/^[-*]\s+/, '');
      if (section) section.items.push(item);
      else cur.intro = cur.intro ? `${cur.intro} ${item}` : item;
    } else if (section?.items.length) {
      // Suite d'une puce sur la ligne suivante.
      section.items[section.items.length - 1] += ` ${line}`;
    } else {
      cur.intro = cur.intro ? `${cur.intro} ${line}` : line;
    }
  }
  return out.sort((a, b) => compareVersions(b.version, a.version));
}

/** Correctif (4e chiffre, `1.2.27.1`) de la même version de base que `current` : la mise à jour
 * montre d'abord ses corrections. Une vraie version (ou un saut de version) s'installe directement. */
export function isSameBaseFix(available: string, current: string): boolean {
  const a = displayVersion(available).split('.');
  const c = displayVersion(current).split('.');
  return a.length === 4 && a.slice(0, 3).join('.') === c.slice(0, 3).join('.');
}

export interface Fixes {
  version: string;
  items: string[];
}

/**
 * Corrections listées dans les notes d'un correctif (texte de la release GitHub, champ `notes` de
 * latest.json) : des titres « ### 1.2.27.2 - date » suivis de puces. Seules les versions plus
 * récentes que `current` sont gardées, la plus récente en premier. Sans aucun titre, les puces
 * vont à `available`.
 */
export function parseFixes(notes: string, available: string, current: string): Fixes[] {
  const out: Fixes[] = [];
  let cur: Fixes | null = null;
  let headed = false;
  for (const raw of notes.split(/\r?\n/)) {
    const line = raw.trim();
    const head = /^###\s+(\d+(?:\.\d+)*)/.exec(line);
    if (head) {
      cur = { version: head[1], items: [] };
      headed = true;
      out.push(cur);
    } else if (/^[-*]\s+/.test(line)) {
      if (!cur && headed) continue;
      if (!cur) {
        cur = { version: displayVersion(available), items: [] };
        out.push(cur);
      }
      cur.items.push(line.replace(/^[-*]\s+/, ''));
    } else if (line && cur?.items.length && !/^#/.test(line) && raw.startsWith(' ')) {
      // Suite d'une puce sur la ligne suivante (indentée).
      cur.items[cur.items.length - 1] += ` ${line}`;
    } else if (line) {
      cur = null;
    }
  }
  return out
    .filter((f) => f.items.length && compareVersions(f.version, displayVersion(current)) > 0)
    .sort((a, b) => compareVersions(b.version, a.version));
}

/** Au plus ce nombre de versions dans la fenêtre (qui a sauté beaucoup de mises à jour). */
export const MAX_NOTES = 5;

/**
 * Notes à montrer pour passer de `since` (dernière version vue, null : inconnue) à `current` :
 * toutes les versions de (since, current], ou seulement `current` si `since` est inconnue.
 */
export function notesBetween(all: ReleaseNotes[], since: string | null, current: string): ReleaseNotes[] {
  const upTo = all.filter((r) => compareVersions(r.version, current) <= 0);
  if (since) return upTo.filter((r) => compareVersions(r.version, since) > 0).slice(0, MAX_NOTES);
  // Sans version de départ (bouton des Paramètres) : les dernières notes publiées, même si la
  // version actuelle est une correction silencieuse sans entrée dans l'historique.
  const latest = upTo.reduce<ReleaseNotes | null>((best, r) => (!best || compareVersions(r.version, best.version) > 0 ? r : best), null);
  return latest ? [latest] : [];
}

/** Découpe un texte en morceaux normaux et en gras (`**...**`), sans HTML. */
export function boldParts(text: string): { text: string; bold: boolean }[] {
  return text
    .split(/\*\*(.+?)\*\*/)
    .map((t, i) => ({ text: t, bold: i % 2 === 1 }))
    .filter((p) => p.text);
}

export const RELEASES = parseReleases(releasesMd);

/**
 * Version dont on montre les notes. Hangar Test (`preview`) montre en avance l'entrée de la
 * prochaine version déjà écrite dans l'historique, pour valider sa fenêtre avant de publier.
 */
export function notesVersion(all: ReleaseNotes[], current: string, preview: boolean): string {
  if (!preview) return current;
  const next = all.find((r) => compareVersions(r.version, displayVersion(current)) > 0);
  return next ? next.version : current;
}
