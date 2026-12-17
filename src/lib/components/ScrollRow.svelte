<script lang="ts">
  // Rangée horizontale de jaquettes (bugs signalés n° 7 et 8) : quand elle dépasse de la fenêtre,
  // le survol montre une barre de défilement (style de la barre latérale) et deux flèches posées
  // sur les jaquettes, à gauche et à droite. Styles de la rangée elle-même : `.row` (base.css).
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';

  // `cover` : largeur des jaquettes (2:3) ; les flèches visent le milieu de leur hauteur, sous la
  // marge interne de 18 px de `.row` (ses marges négatives passent au conteneur).
  let { cover, children }: { cover: number; children: Snippet } = $props();

  let row = $state<HTMLElement>();
  let hovered = $state(false);
  let overflowing = $state(false);
  let atStart = $state(true);
  let atEnd = $state(true);

  function update() {
    if (!row) return;
    const max = row.scrollWidth - row.clientWidth;
    overflowing = max > 1;
    atStart = row.scrollLeft <= 1;
    atEnd = row.scrollLeft >= max - 1;
  }

  $effect(() => {
    if (!row) return;
    const ro = new ResizeObserver(update);
    ro.observe(row);
    // Le nombre de cartes change sans que la rangée change de taille.
    const mo = new MutationObserver(update);
    mo.observe(row, { childList: true });
    update();
    return () => {
      ro.disconnect();
      mo.disconnect();
    };
  });

  function page(dir: 1 | -1) {
    if (!row) return;
    const smooth = !matchMedia('(prefers-reduced-motion: reduce)').matches;
    row.scrollBy({ left: dir * row.clientWidth * 0.8, behavior: smooth ? 'smooth' : 'auto' });
  }
</script>

<!-- Survol purement visuel (barre et flèches) : au clavier, les flèches restent atteignables. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="wrap"
  style:--arrow-top="{18 + Math.round(cover * 0.75)}px"
  onpointerenter={() => (hovered = true)}
  onpointerleave={() => (hovered = false)}
>
  <!-- La barre au survol passe par une classe : Chromium ne repeint pas la barre sur :hover. -->
  <div class="row" class:overflowing class:hovered bind:this={row} onscroll={update}>
    {@render children()}
  </div>
  {#if overflowing}
    <button
      class="arrow left"
      class:shown={hovered && !atStart}
      aria-label="Faire défiler vers la gauche"
      tabindex={atStart ? -1 : 0}
      onclick={() => page(-1)}><Icon name="chevronRight" size={20} stroke={2.2} class="flip" /></button
    >
    <button
      class="arrow right"
      class:shown={hovered && !atEnd}
      aria-label="Faire défiler vers la droite"
      tabindex={atEnd ? -1 : 0}
      onclick={() => page(1)}><Icon name="chevronRight" size={20} stroke={2.2} /></button
    >
  {/if}
</div>

<style>
  .wrap {
    position: relative;
  }

  .arrow {
    position: absolute;
    top: var(--arrow-top);
    width: 40px;
    height: 40px;
    margin-top: -20px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.55);
    color: #fff;
    z-index: 5;
    opacity: 0;
    pointer-events: none;
    transition:
      opacity 0.2s,
      transform 0.2s;
  }

  .left {
    left: 10px;
  }

  .right {
    right: 10px;
  }

  .arrow.shown,
  .arrow:focus-visible {
    opacity: 1;
    pointer-events: auto;
    /* Flou seulement quand la flèche se voit. */
    backdrop-filter: blur(10px);
  }

  .arrow:hover {
    transform: scale(1.1);
  }

  .arrow :global(.flip) {
    transform: rotate(180deg);
  }

  @media (prefers-reduced-motion: reduce) {
    .arrow {
      transition: none;
    }
  }
</style>
