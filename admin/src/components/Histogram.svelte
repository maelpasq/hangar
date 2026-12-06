<script lang="ts">
  // Histogramme par jour (inscriptions de l'accueil, visites du site), le dernier jour en accent plein.
  import { num, shortDate } from '../format';

  let { title, noun, days }: { title: string; noun: string; days: { day: number; n: number }[] } = $props();

  // 158 px pour le plus haut jour (190 px moins 28 px de marge haute et 4 px de base).
  const PLOT = 158;
  const max = $derived(Math.max(1, ...days.map((d) => d.n)));
  const total = $derived(days.reduce((n, d) => n + d.n, 0));
</script>

<div class="card chart">
  <div class="card-head top">
    <div>
      <h2>{title}</h2>
      <p class="card-sub">{days.length} derniers jours</p>
    </div>
    <div class="total">
      <span class="total-n">{num(total)}</span>
      <span class="card-sub">{noun}</span>
    </div>
  </div>
  <div
    class="plot"
    role="img"
    aria-label={`Histogramme des ${noun} sur ${days.length} jours : ${num(total)} au total, au plus ${num(max)} en un jour`}
  >
    <div class="guide" style:top="28px" aria-hidden="true"></div>
    <div class="guide" style:top="109px" aria-hidden="true"></div>
    {#each days as d, i (d.day)}
      {@const h = Math.max(4, Math.round((d.n / max) * PLOT))}
      <div class="barcol" aria-hidden="true">
        <span class="tip" style:bottom="{h + 6}px">{num(d.n)} le {shortDate(d.day)}</span>
        <div class="bar" class:today={i === days.length - 1} style:height="{h}px"></div>
      </div>
    {/each}
  </div>
  {#if days.length}
    <div class="axis" aria-hidden="true">
      <span>{shortDate(days[0].day)}</span>
      <span>{shortDate(days[Math.floor(days.length / 2)].day)}</span>
      <span>Aujourd’hui</span>
    </div>
  {/if}
</div>

<style>
  .chart {
    padding: 22px 24px;
    display: flex;
    flex-direction: column;
    gap: 18px;
    grid-column: span 2;
  }

  .top {
    align-items: flex-start;
  }

  .total {
    display: flex !important;
    flex-direction: row !important;
    align-items: baseline;
    gap: 8px !important;
  }

  .total-n {
    font-size: 26px;
    font-weight: 700;
    letter-spacing: -0.6px;
    color: var(--strong);
    font-variant-numeric: tabular-nums;
  }

  .plot {
    position: relative;
    height: 190px;
    display: flex;
    align-items: flex-end;
    gap: 5px;
    padding-top: 28px;
    border-bottom: 1px solid var(--border-2);
  }

  .guide {
    position: absolute;
    left: 0;
    right: 0;
    border-top: 1px dashed rgb(var(--ink) / 0.06);
  }

  .barcol {
    position: relative;
    flex: 1;
    height: 100%;
    display: flex;
    align-items: flex-end;
    justify-content: center;
  }

  .bar {
    width: 100%;
    max-width: 22px;
    border-radius: 6px 6px 3px 3px;
    background: color-mix(in srgb, var(--accent) 42%, transparent);
    transition:
      height 0.6s var(--ease),
      background 0.15s;
  }

  .bar.today {
    background: var(--accent);
  }

  .barcol:hover .bar {
    background: var(--accent-text);
  }

  .tip {
    position: absolute;
    padding: 3px 7px;
    border-radius: 7px;
    background: rgb(var(--popover));
    border: 1px solid rgb(var(--ink) / 0.1);
    font-size: 11.5px;
    color: var(--strong);
    white-space: nowrap;
    pointer-events: none;
    z-index: 2;
    opacity: 0;
    transition: opacity 0.15s;
  }

  .barcol:hover .tip {
    opacity: 1;
  }

  .axis {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    color: var(--muted-2);
  }

  @media (max-width: 900px) {
    .chart {
      grid-column: auto;
    }
  }
</style>
