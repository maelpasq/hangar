// Chiffres du site de téléchargement (https://hangar.pamalstudio.fr), lus dans le dashboard (écran Site).
//
// Visites : le site envoie `POST /site/visite` une fois par onglet ouvert (sessionStorage). Rien n'est
// gardé de la visite elle-même : seul le nombre de visites du jour (UTC) augmente. L'empreinte de
// l'adresse IP ne sert qu'à la limite (20 visites par heure), comme pour les icônes et les bugs.
//
// Téléchargements depuis le site : chaque clic sur un bouton de téléchargement envoie
// `POST /site/telechargement` (corps : `windows`, `mac` ou `linux`) ; seul le nombre de l'heure augmente.
//
// Téléchargements en tout : les compteurs que GitHub tient pour chaque fichier des releases, lus
// par le Worker (gardés 10 minutes par le cache de Cloudflare). Ceux de GitHub = tout moins le site.
import { sql } from 'drizzle-orm';
import { Hono, type Context } from 'hono';
import { hit } from './bug';
import { hashToken } from './crypto';
import type { Db } from './env';
import { siteDownloads, siteVisits } from './schema';

/** Adresses d'où une visite est comptée. */
export const SITE_ORIGINS = ['https://hangar.pamalstudio.fr'];
const PER_IP_PER_HOUR = 20;
const DL_PER_IP_PER_HOUR = 10;
export const HOUR = 3_600_000;
export const SITE_OS = ['windows', 'mac', 'linux'] as const;
export const DAY = 86_400_000;
const BOT = /bot|crawl|spider|slurp|preview|headless|lighthouse/i;
const REPO = 'maelpasq/hangar';

export function siteRoutes(db: Db) {
  const r = new Hono();
  /** Vrai si la requête vient du site, d'un navigateur, et reste sous la limite de son adresse. */
  async function counted(c: Context, kind: string, max: number, now: number): Promise<boolean> {
    if (!SITE_ORIGINS.includes(c.req.header('origin') ?? '')) return false;
    if (BOT.test(c.req.header('user-agent') ?? '')) return false;
    const who = await hashToken(`site:${c.req.header('cf-connecting-ip') ?? 'inconnu'}`);
    return (await hit(db, `site:${kind}:${who}:${Math.floor(now / HOUR)}`, now)) <= max;
  }

  // Réponse vide dans tous les cas : le site n'attend rien (sendBeacon).
  r.post('/visite', async (c) => {
    const ok = () => c.body(null, 204);
    const now = Date.now();
    if (!(await counted(c, 'ip', PER_IP_PER_HOUR, now))) return ok();
    await db
      .insert(siteVisits)
      .values({ day: Math.floor(now / DAY), visits: 1 })
      .onConflictDoUpdate({ target: siteVisits.day, set: { visits: sql`${siteVisits.visits} + 1` } });
    return ok();
  });
  r.post('/telechargement', async (c) => {
    const ok = () => c.body(null, 204);
    const os = (await c.req.text().catch(() => '')).trim();
    if (!(SITE_OS as readonly string[]).includes(os)) return ok();
    const now = Date.now();
    if (!(await counted(c, 'dl', DL_PER_IP_PER_HOUR, now))) return ok();
    await db
      .insert(siteDownloads)
      .values({ hour: Math.floor(now / HOUR), os, n: 1 })
      .onConflictDoUpdate({ target: [siteDownloads.hour, siteDownloads.os], set: { n: sql`${siteDownloads.n} + 1` } });
    return ok();
  });
  return r;
}

/** Téléchargements d'une version, par sorte de fichier. */
export interface ReleaseDownloads {
  /** `1.2.31` ou `1.2.31.2` (correctif). */
  version: string;
  at: number;
  /** `Hangar-Setup.exe` : le bouton du site. */
  windows: number;
  /** `.dmg`. */
  mac: number;
  /** `.AppImage`. */
  linux: number;
  /** Installeur versionné (`_x64-setup.exe`) et archive macOS (`.app.tar.gz`) : surtout les mises à jour automatiques. */
  updates: number;
  /** Clics sur un bouton de téléchargement du site pendant que cette version était la dernière. */
  site: number;
}

interface GhAsset {
  name: string;
  download_count: number;
}
interface GhRelease {
  tag_name: string;
  published_at: string | null;
  draft: boolean;
  assets: GhAsset[];
}

/** Classe les fichiers d'une release (signatures et `latest.json` ignorés). */
export function downloadsOf(rel: GhRelease): ReleaseDownloads {
  const d: ReleaseDownloads = {
    version: rel.tag_name.replace(/^v/, '').replace('+', '.'),
    at: rel.published_at ? Date.parse(rel.published_at) : 0,
    windows: 0,
    mac: 0,
    linux: 0,
    updates: 0,
    site: 0
  };
  for (const a of rel.assets) {
    const n = a.download_count;
    if (a.name === 'Hangar-Setup.exe') d.windows += n;
    else if (a.name.endsWith('.dmg')) d.mac += n;
    else if (a.name.endsWith('.AppImage')) d.linux += n;
    else if (a.name.endsWith('-setup.exe') || a.name.endsWith('.app.tar.gz')) d.updates += n;
  }
  return d;
}

/**
 * Range chaque heure de clics du site sous la version alors la dernière publiée (`rels` de la plus
 * récente à la plus ancienne ; le milieu de l'heure départage une version sortie dans l'heure).
 */
export function attributeSite(rels: ReleaseDownloads[], clicks: { hour: number; n: number }[]): void {
  for (const c of clicks) {
    const t = c.hour * HOUR + HOUR / 2;
    const rel = rels.find((r) => r.at <= t);
    if (rel) rel.site += c.n;
  }
}

/** Releases publiées, de la plus récente à la plus ancienne ; `null` si GitHub ne répond pas. */
export async function releaseDownloads(): Promise<ReleaseDownloads[] | null> {
  const out: ReleaseDownloads[] = [];
  for (let page = 1; page <= 5; page++) {
    const res = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=100&page=${page}`, {
      headers: { accept: 'application/vnd.github+json', 'user-agent': 'hangar-api' },
      cf: { cacheTtl: 600, cacheEverything: true }
    } as RequestInit).catch(() => null);
    if (!res?.ok) return out.length ? out : null;
    const list = (await res.json()) as GhRelease[];
    out.push(...list.filter((r) => !r.draft).map(downloadsOf));
    if (list.length < 100) break;
  }
  return out;
}
