<script lang="ts">
  // Site de téléchargement : visites par jour (compteur sans cookie du site) et téléchargements
  // par version (compteurs des fichiers des releases GitHub), séparés entre le site (clics sur ses
  // boutons) et GitHub (le reste).
  import Icon, { type IconName } from '../../../src/lib/components/Icon.svelte';
  import { TINTS } from '../badges.svelte';
  import { api, type SiteStats } from '../api';
  import Histogram from '../components/Histogram.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import { ago, date, num } from '../format';

  let data = $state<SiteStats | null>(null);
  let failed = $state(false);
  let loading = $state(false);
  let at = $state(0);
  let now = $state(Date.now());

  async function load() {
    loading = true;
    try {
      data = await api.site();
      failed = false;
      at = now = Date.now();
    } catch {
      failed = true;
    } finally {
      loading = false;
    }
  }
  load();

  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(t);
  });

  type Rel = NonNullable<SiteStats['releases']>[number];
  const installs = (r: Rel) => r.windows + r.mac + r.linux;
  // Un clic du site peut ne pas aller au bout : jamais moins de 0 pour GitHub.
  const github = (r: Rel) => Math.max(0, installs(r) - r.site);
  const rels = $derived(data?.releases ?? []);
  const sumOf = (f: (r: (typeof rels)[number]) => number) => rels.reduce((n, r) => n + f(r), 0);

  const tiles = $derived<{ label: string; icon: IconName; color: string; value: number; note: string }[]>(
    data
      ? [
          { label: 'Visites aujourd’hui', icon: 'eye', color: TINTS.info, value: data.visits.at(-1)?.n ?? 0, note: 'Jour UTC en cours' },
          {
            label: 'Visites sur 7 jours',
            icon: 'clock',
            color: 'var(--success)',
            value: data.visits.slice(-7).reduce((n, d) => n + d.n, 0),
            note: `${num(data.visitsTotal)} depuis le début`
          },
          {
            label: 'Depuis le site',
            icon: 'download',
            color: 'var(--accent)',
            value: data.siteDownloads,
            note: `${num(data.siteDownloadsWeek)} sur 7 jours`
          },
          {
            label: 'Depuis GitHub',
            icon: 'external',
            color: 'var(--star)',
            value: sumOf(github),
            note: `Plus ${num(sumOf((r) => r.updates))} mises à jour`
          }
        ]
      : []
  );
</script>

<PageHeader title="Site" sub={`Visites de hangar.pamalstudio.fr et téléchargements de chaque version.${at ? ` Mis à jour ${ago(at, now)}.` : ''}`}>
  {#snippet actions()}
    <button class="btn" type="button" disabled={loading} onclick={load}><Icon name="refresh" size={16} />Actualiser</button>
    <a class="btn" href="https://hangar.pamalstudio.fr" target="_blank" rel="noopener"><Icon name="external" size={16} />Ouvrir le site</a>
  {/snippet}
</PageHeader>

{#if failed && !data}
  <p class="error">Impossible de charger les chiffres.</p>
{:else if !data}
  <p class="muted">Chargement…</p>
{:else}
  <section class="kpis" aria-label="Chiffres clés">
    {#each tiles as t (t.label)}
      <div class="card kpi">
        <div class="kpi-head">
          <span class="kpi-label">{t.label}</span>
          <span class="tint kpi-icon" style:--c={t.color}><Icon name={t.icon} size={16} /></span>
        </div>
        <span class="kpi-value">{num(t.value)}</span>
        <span class="kpi-note">{t.note}</span>
      </div>
    {/each}
  </section>

  <section class="blocks">
    <Histogram title="Visites par jour" noun="visites" days={data.visits} />
  </section>

  <section class="card versions">
    <div class="card-head">
      <div>
        <h2>Téléchargements par version</h2>
        <p class="card-sub">
          Installations : le bouton du site pour Windows, le .dmg pour macOS, l’AppImage pour Linux. Site : clics sur un bouton de
          téléchargement du site pendant que la version était la dernière{data.siteSince
            ? `, comptés depuis le ${date(data.siteSince)}`
            : ', pas encore comptés'}. GitHub : le reste. Mises à jour : l’installeur versionné et l’archive macOS, surtout téléchargés
          par la mise à jour automatique de Hangar.
        </p>
      </div>
    </div>
    {#if data.releases === null}
      <p class="error">GitHub ne répond pas pour l’instant (quota atteint ?). Réessaie dans quelques minutes.</p>
    {:else if !rels.length}
      <p class="empty">Aucune version publiée.</p>
    {:else}
      <div class="wrap">
        <table>
          <thead>
            <tr>
              <th scope="col">Version</th>
              <th scope="col">Publiée</th>
              <th scope="col" class="n">Site</th>
              <th scope="col" class="n">GitHub</th>
              <th scope="col" class="n">Installations</th>
              <th scope="col" class="n">Windows</th>
              <th scope="col" class="n">macOS</th>
              <th scope="col" class="n">Linux</th>
              <th scope="col" class="n">Mises à jour</th>
            </tr>
          </thead>
          <tbody>
            {#each rels as r (r.version)}
              <tr>
                <th scope="row" class="mono version">{r.version}</th>
                <td class="when">{r.at ? date(r.at) : ''}</td>
                <td class="n">{num(r.site)}</td>
                <td class="n">{num(github(r))}</td>
                <td class="n strong">{num(installs(r))}</td>
                <td class="n">{num(r.windows)}</td>
                <td class="n">{num(r.mac)}</td>
                <td class="n">{num(r.linux)}</td>
                <td class="n">{num(r.updates)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </section>
{/if}

<style>
  .versions {
    padding: 22px 8px 8px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .versions .card-head {
    padding: 0 16px;
  }

  .wrap {
    overflow-x: auto;
  }

  table {
    min-width: 900px;
  }

  th.version {
    padding: 14px 16px;
    border-top: 1px solid var(--border-1);
    font-size: 12.5px;
    font-weight: 500;
    letter-spacing: 0;
    text-transform: none;
    color: var(--text);
  }

  .n {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  td.n {
    color: var(--text-2);
  }

  td.strong {
    font-weight: 600;
    color: var(--strong);
  }

  .when {
    white-space: nowrap;
    color: var(--text-3);
    font-size: 13px;
  }
</style>
