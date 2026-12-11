<script lang="ts">
  // Illustration animée de la vitrine « epic » (fenêtre des nouveautés) : l'ancien launcher Epic
  // s'efface derrière le nouveau, et les jeux passent d'Epic à Hangar, qui valide. Jaquettes
  // inventées (dégradés), tout est décoratif (aria-hidden).
  import { STORE_LOGOS } from '../store-logos';
  import Logo from './Logo.svelte';

  // Repère de 600 x 220 (même rapport que le bandeau).
  const W = 600;
  const H = 220;
  const pct = (v: number, of: number) => `${(v / of) * 100}%`;

  /** Jaquettes qui voyagent d'Epic vers Hangar, l'une après l'autre. */
  const covers = [
    ['#f5576c', '#7b2ff7'],
    ['#43e97b', '#1a7f8e'],
    ['#fbc02d', '#e64a19'],
    ['#4facfe', '#3a3fd8']
  ];

  const sparks = [
    [40, 30], [120, 20], [176, 196], [262, 18], [338, 206], [420, 24], [486, 200], [590, 100], [12, 100], [560, 28], [70, 200]
  ];
</script>

<div class="art on-dark" aria-hidden="true">
  <div class="glow"></div>

  {#each sparks as [x, y], i (i)}
    <svg class="spark" style:left={pct(x, W)} style:top={pct(y, H)} style:animation-delay="{(i * 0.41) % 3.2}s" viewBox="0 0 20 20"
      ><path d="M10 0 Q11 9 20 10 Q11 11 10 20 Q9 11 0 10 Q9 9 10 0 Z" /></svg
    >
  {/each}

  <!-- Piste entre les deux tuiles, parcourue par les jaquettes. -->
  <div class="track" style:left={pct(196, W)} style:top={pct(104, H)} style:width={pct(208, W)}>
    <span class="flow"></span>
  </div>
  {#each covers as [a, b], i (i)}
    <span
      class="cover"
      style:left={pct(196, W)}
      style:top={pct(104, H)}
      style:background="linear-gradient(150deg, {a}, {b})"
      style:animation-delay="{1.2 + i * 1.1}s"
    ></span>
  {/each}

  <!-- Epic : l'ancien launcher s'efface, le nouveau prend sa place. -->
  <span class="tile old" style:left={pct(140, W)} style:top={pct(104, H)}>
    <svg viewBox="0 0 24 24" width="40" height="40" fill="currentColor"><path d={STORE_LOGOS.epic} /></svg>
  </span>
  <span class="tile epic" style:left={pct(140, W)} style:top={pct(104, H)}>
    <svg viewBox="0 0 24 24" width="44" height="44" fill="currentColor"><path d={STORE_LOGOS.epic} /></svg>
    <span class="shine"></span>
  </span>
  <span class="chip" style:left={pct(140, W)} style:top={pct(174, H)}>Nouveau launcher</span>

  <!-- Hangar suit et valide. -->
  <span class="tile hangar" style:left={pct(460, W)} style:top={pct(104, H)}>
    <Logo size={50} tone="light" />
    <span class="check">
      <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"
        ><path d="M5 12.5l4.5 4.5L19 7.5" /></svg
      >
    </span>
  </span>
  <span class="chip ok" style:left={pct(460, W)} style:top={pct(174, H)}>Hangar à jour</span>
</div>

<style>
  .art {
    position: relative;
    flex-shrink: 0;
    aspect-ratio: 600 / 220;
    overflow: hidden;
    background: linear-gradient(180deg, #14151b 0%, #0b0c10 100%);
    border-bottom: 1px solid var(--border-2);
    isolation: isolate;
  }

  .glow {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(circle at 23% 47%, rgb(255 255 255 / 0.13) 0%, transparent 24%),
      radial-gradient(circle at 77% 47%, color-mix(in srgb, var(--accent) 42%, transparent) 0%, transparent 28%),
      radial-gradient(ellipse at 50% 130%, color-mix(in srgb, var(--accent) 24%, transparent) 0%, transparent 60%);
    animation: eaBreath 5s ease-in-out infinite;
  }

  .spark {
    position: absolute;
    width: 8px;
    height: 8px;
    margin: -4px 0 0 -4px;
    fill: #fff;
    opacity: 0.15;
    animation: eaTwinkle 3.2s ease-in-out infinite;
  }

  .tile {
    position: absolute;
    width: 92px;
    height: 92px;
    display: grid;
    place-items: center;
    transform: translate(-50%, -50%);
    border-radius: 24px;
    overflow: hidden;
  }

  /* Ancien launcher : gris, il recule et disparaît. */
  .old {
    background: #2a2b31;
    color: #8a8d96;
    border: 1px solid rgb(255 255 255 / 0.08);
    animation: eaOld 1.4s 0.3s var(--ease) both;
  }

  .epic {
    background: linear-gradient(160deg, #2b2d34, #121318);
    color: #fff;
    border: 1px solid rgb(255 255 255 / 0.16);
    box-shadow:
      0 18px 40px rgb(0 0 0 / 0.55),
      0 0 40px rgb(255 255 255 / 0.1);
    animation: eaNew 0.7s 0.9s var(--ease-pop) both;
  }

  .hangar {
    overflow: visible;
    background: linear-gradient(160deg, rgb(40 38 58 / 0.96), rgb(20 19 30 / 0.96));
    border: 1px solid rgb(255 255 255 / 0.14);
    box-shadow:
      0 18px 40px rgb(0 0 0 / 0.55),
      0 0 46px var(--accent-glow);
    animation: eaPop 0.6s 0.2s var(--ease-pop) both;
  }

  .check {
    position: absolute;
    top: -8px;
    right: -8px;
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: #3fb950;
    color: #fff;
    box-shadow:
      0 0 0 3px #14151b,
      0 0 18px rgb(63 185 80 / 0.6);
    animation: hgPopIn 0.5s 2.2s var(--ease-pop) both;
  }

  .chip {
    position: absolute;
    transform: translateX(-50%);
    padding: 3px 10px;
    border-radius: 999px;
    background: rgb(255 255 255 / 0.08);
    border: 1px solid rgb(255 255 255 / 0.14);
    color: #fff;
    font-size: 11px;
    font-weight: 600;
    white-space: nowrap;
    animation: eaRise 0.5s 1.2s var(--ease) both;
  }

  .chip.ok {
    background: rgb(63 185 80 / 0.16);
    border-color: rgb(63 185 80 / 0.45);
    color: #7ee08f;
    animation-delay: 2.4s;
  }

  /* Piste pointillée animée d'Epic vers Hangar. */
  .track {
    position: absolute;
    height: 2px;
    margin-top: -1px;
    background: repeating-linear-gradient(90deg, rgb(255 255 255 / 0.22) 0 6px, transparent 6px 12px);
    background-size: 24px 2px;
    animation:
      eaRise 0.5s 1s var(--ease) both,
      eaDash 0.8s linear infinite;
  }

  .flow {
    position: absolute;
    inset: -3px 0;
    background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--accent) 70%, transparent), transparent);
    background-size: 40% 100%;
    background-repeat: no-repeat;
    filter: blur(2px);
    animation: eaFlow 2.2s 1.2s ease-in-out infinite;
  }

  .cover {
    position: absolute;
    width: 26px;
    height: 36px;
    margin: -18px 0 0 -13px;
    border-radius: 5px;
    box-shadow: 0 6px 14px rgb(0 0 0 / 0.5);
    border: 1px solid rgb(255 255 255 / 0.2);
    opacity: 0;
    animation: eaTravel 4.4s var(--ease) infinite;
  }

  /* Reflet qui balaie la tuile Epic de temps en temps. */
  .shine {
    position: absolute;
    inset: 0;
    background: linear-gradient(105deg, transparent 35%, rgb(255 255 255 / 0.18) 50%, transparent 65%);
    transform: translateX(-120%);
    animation: eaShine 5s 2s ease-in-out infinite;
  }

  @keyframes eaOld {
    0% {
      opacity: 1;
      transform: translate(-50%, -50%);
      filter: grayscale(1);
    }
    100% {
      opacity: 0;
      transform: translate(-78%, -50%) scale(0.7) rotate(-8deg);
      filter: grayscale(1) blur(2px);
    }
  }

  @keyframes eaNew {
    from {
      opacity: 0;
      transform: translate(-50%, -50%) scale(0.6);
    }
    to {
      opacity: 1;
      transform: translate(-50%, -50%);
    }
  }

  @keyframes eaPop {
    from {
      opacity: 0;
      transform: translate(-50%, -40%) scale(0.9);
    }
    to {
      opacity: 1;
      transform: translate(-50%, -50%);
    }
  }

  @keyframes eaRise {
    from {
      opacity: 0;
      translate: 0 6px;
    }
    to {
      opacity: 1;
      translate: 0 0;
    }
  }

  @keyframes eaDash {
    to {
      background-position: 24px 0;
    }
  }

  @keyframes eaFlow {
    from {
      background-position: -60% 0;
    }
    to {
      background-position: 160% 0;
    }
  }

  /* Une jaquette sort d'Epic, traverse la piste et entre dans Hangar. */
  @keyframes eaTravel {
    0% {
      opacity: 0;
      transform: translateX(0) scale(0.6) rotate(-6deg);
    }
    8% {
      opacity: 1;
      transform: translateX(10px) scale(1) rotate(-4deg);
    }
    38% {
      opacity: 1;
      transform: translateX(198px) scale(1) rotate(4deg);
    }
    46%,
    100% {
      opacity: 0;
      transform: translateX(212px) scale(0.5) rotate(6deg);
    }
  }

  @keyframes eaShine {
    0%,
    60% {
      transform: translateX(-120%);
    }
    85%,
    100% {
      transform: translateX(120%);
    }
  }

  @keyframes eaTwinkle {
    0%,
    100% {
      opacity: 0.12;
      transform: scale(0.7);
    }
    50% {
      opacity: 0.75;
      transform: scale(1.1);
    }
  }

  @keyframes eaBreath {
    0%,
    100% {
      opacity: 0.85;
    }
    50% {
      opacity: 1;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .art * {
      animation: none !important;
    }

    .old,
    .cover,
    .shine,
    .flow {
      display: none;
    }
  }
</style>
