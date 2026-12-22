<script lang="ts">
  // Illustration animée de la vitrine « linux » (fenêtre des nouveautés) : Hangar rejoint Linux à
  // gauche ; à droite, le mode manette sur une télé, où le choix passe d'une jaquette à l'autre.
  // Jaquettes inventées (dégradés), tout est décoratif (aria-hidden).
  import Logo from './Logo.svelte';

  // Repère de 600 x 220 (même rapport que le bandeau).
  const W = 600;
  const H = 220;
  const pct = (v: number, of: number) => `${(v / of) * 100}%`;

  const covers = [
    ['#f5576c', '#7b2ff7'],
    ['#43e97b', '#1a7f8e'],
    ['#fbc02d', '#e64a19'],
    ['#4facfe', '#3a3fd8']
  ];

  const sparks = [
    [36, 34], [70, 186], [118, 18], [228, 40], [262, 190], [300, 22], [566, 26], [584, 120], [18, 110], [520, 206]
  ];
</script>

<div class="art on-dark" aria-hidden="true">
  <div class="glow"></div>

  {#each sparks as [x, y], i (i)}
    <svg class="spark" style:left={pct(x, W)} style:top={pct(y, H)} style:animation-delay="{(i * 0.41) % 3.2}s" viewBox="0 0 20 20"
      ><path d="M10 0 Q11 9 20 10 Q11 11 10 20 Q9 11 0 10 Q9 9 10 0 Z" /></svg
    >
  {/each}

  <!-- Linux : le manchot, et Hangar qui s'y pose. -->
  <span class="tile" style:left={pct(150, W)} style:top={pct(96, H)}>
    <svg class="tux" viewBox="0 0 64 72" width="66" height="74">
      <path d="M12 38 Q3 47 6 56 Q12 55 16 48 Z M52 38 Q61 47 58 56 Q52 55 48 48 Z" fill="#17181d" />
      <path d="M32 3 C21 3 18 11 18.5 20 C18.5 28 10 36 10 50 C10 62 20 67 32 67 C44 67 54 62 54 50 C54 36 45.5 28 45.5 20 C46 11 43 3 32 3 Z" fill="#23252c" />
      <path d="M32 27 C25 27 18 40 18 51 C18 60 24 63 32 63 C40 63 46 60 46 51 C46 40 39 27 32 27 Z" fill="#f4f4f7" />
      <ellipse cx="26.8" cy="17" rx="4.6" ry="5.6" fill="#fff" />
      <ellipse cx="37.2" cy="17" rx="4.6" ry="5.6" fill="#fff" />
      <g class="eyes"><circle cx="28" cy="18" r="2.1" fill="#111" /><circle cx="36" cy="18" r="2.1" fill="#111" /></g>
      <path d="M32 20.5 C36 20.5 40 23.5 40 25.5 C40 28 35 30.5 32 30.5 C29 30.5 24 28 24 25.5 C24 23.5 28 20.5 32 20.5 Z" fill="#fbb829" />
      <path d="M12 60 Q20 56 26 64 Q28 70 20 70 Q9 70 8 66 Q8 62 12 60 Z M52 60 Q44 56 38 64 Q36 70 44 70 Q55 70 56 66 Q56 62 52 60 Z" fill="#fbb829" />
    </svg>
    <span class="hangar"><Logo size={24} tone="light" /></span>
  </span>
  <span class="chip" style:left={pct(150, W)} style:top={pct(170, H)}>Hangar sur Linux</span>

  <!-- Mode manette : la télé, ses jaquettes et la manette devant. -->
  <span class="tv" style:left={pct(422, W)} style:top={pct(88, H)}>
    <span class="line big"></span>
    <span class="line"></span>
    <span class="row">
      {#each covers as [a, b], i (i)}
        <span class="cover" style:background="linear-gradient(150deg, {a}, {b})" style:animation-delay="{1 + i * 1.2}s"></span>
      {/each}
    </span>
  </span>
  <svg class="pad" style:left={pct(516, W)} style:top={pct(140, H)} viewBox="0 0 96 64" width="92" height="61">
    <path
      d="M27 8 Q32 5 37 8 H59 Q64 5 69 8 C82 9 88 24 91 42 C93 56 84 62 76 54 L67 44 H29 L20 54 C12 62 3 56 5 42 C8 24 14 9 27 8 Z"
      fill="#f1eff7"
    />
    <path d="M25 17 h6 v5 h5 v6 h-5 v5 h-6 v-5 h-5 v-6 h5 Z" fill="#3a3648" />
    <circle cx="70" cy="17.5" r="3.6" fill="#fbc02d" /><circle cx="62.5" cy="25" r="3.6" fill="#4facfe" />
    <circle cx="77.5" cy="25" r="3.6" fill="#f5576c" /><circle class="a" cx="70" cy="32.5" r="3.6" fill="#3fb950" />
    <circle cx="48" cy="17" r="3.4" fill="#8a5cff" />
  </svg>
  <span class="chip" style:left={pct(422, W)} style:top={pct(170, H)}>Mode manette</span>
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
      radial-gradient(circle at 25% 44%, rgb(251 184 41 / 0.2) 0%, transparent 25%),
      radial-gradient(circle at 70% 42%, color-mix(in srgb, var(--accent) 42%, transparent) 0%, transparent 34%),
      radial-gradient(ellipse at 50% 130%, color-mix(in srgb, var(--accent) 24%, transparent) 0%, transparent 60%);
    animation: laBreath 5s ease-in-out infinite;
  }

  .spark {
    position: absolute;
    width: 8px;
    height: 8px;
    margin: -4px 0 0 -4px;
    fill: #fff;
    opacity: 0.15;
    animation: laTwinkle 3.2s ease-in-out infinite;
  }

  .tile {
    position: absolute;
    width: 112px;
    height: 112px;
    display: grid;
    place-items: center;
    transform: translate(-50%, -50%);
    border-radius: 28px;
    background: linear-gradient(160deg, #4a4d59, #23252d);
    border: 1px solid rgb(255 255 255 / 0.18);
    box-shadow:
      0 18px 40px rgb(0 0 0 / 0.55),
      0 0 46px rgb(251 184 41 / 0.16);
    animation: laPop 0.6s 0.15s var(--ease-pop) both;
  }

  .tux {
    transform-origin: 50% 100%;
    animation: laSway 4s 1s ease-in-out infinite;
  }

  .eyes {
    animation: laLook 6s 1.5s ease-in-out infinite;
  }

  .hangar {
    position: absolute;
    right: -12px;
    bottom: -8px;
    width: 42px;
    height: 42px;
    display: grid;
    place-items: center;
    border-radius: 13px;
    background: linear-gradient(160deg, #28263a, #14131e);
    border: 1px solid rgb(255 255 255 / 0.18);
    box-shadow:
      0 0 0 3px #101117,
      0 0 24px var(--accent-glow);
    animation: hgPopIn 0.5s 0.8s var(--ease-pop) both;
  }

  .tv {
    position: absolute;
    width: 214px;
    height: 124px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 14px 14px 0;
    transform: translate(-50%, -50%);
    border-radius: 14px;
    background: linear-gradient(150deg, color-mix(in srgb, var(--accent) 38%, #14131e), #14131e 70%);
    border: 3px solid #2d2e37;
    box-shadow: 0 18px 40px rgb(0 0 0 / 0.55);
    animation: laPop 0.6s 0.35s var(--ease-pop) both;
  }

  .line {
    width: 54px;
    height: 5px;
    border-radius: 3px;
    background: rgb(255 255 255 / 0.28);
  }

  .line.big {
    width: 92px;
    height: 8px;
    background: rgb(255 255 255 / 0.85);
  }

  .row {
    display: flex;
    gap: 9px;
    margin-top: 9px;
  }

  .cover {
    width: 36px;
    height: 50px;
    border-radius: 6px;
    border: 1px solid rgb(255 255 255 / 0.18);
    animation: laFocus 4.8s var(--ease) infinite;
  }

  .pad {
    position: absolute;
    transform: translate(-50%, -50%) rotate(-8deg);
    filter: drop-shadow(0 10px 16px rgb(0 0 0 / 0.6));
    animation: laPad 0.6s 0.7s var(--ease-pop) both;
  }

  .a {
    transform-box: fill-box;
    transform-origin: center;
    animation: laPress 1.2s 1s ease-in-out infinite;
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
    animation: laRise 0.5s 0.9s var(--ease) both;
  }

  @keyframes laPop {
    from {
      opacity: 0;
      transform: translate(-50%, -40%) scale(0.9);
    }
    to {
      opacity: 1;
      transform: translate(-50%, -50%);
    }
  }

  @keyframes laPad {
    from {
      opacity: 0;
      transform: translate(-50%, -10%) rotate(6deg);
    }
    to {
      opacity: 1;
      transform: translate(-50%, -50%) rotate(-8deg);
    }
  }

  @keyframes laRise {
    from {
      opacity: 0;
      translate: 0 6px;
    }
    to {
      opacity: 1;
      translate: 0 0;
    }
  }

  @keyframes laSway {
    0%,
    100% {
      transform: rotate(-2.5deg);
    }
    50% {
      transform: rotate(2.5deg);
    }
  }

  @keyframes laLook {
    0%,
    45%,
    100% {
      transform: translateX(0);
    }
    55%,
    90% {
      transform: translateX(1.8px);
    }
  }

  /* Le choix reste un quart du cycle sur chaque jaquette. */
  @keyframes laFocus {
    0%,
    30%,
    100% {
      transform: scale(1);
      box-shadow: none;
    }
    5%,
    25% {
      transform: scale(1.14);
      box-shadow:
        0 0 0 2px #14131e,
        0 0 0 4px var(--accent),
        0 0 18px var(--accent-glow);
    }
  }

  @keyframes laPress {
    0%,
    30%,
    100% {
      transform: scale(1);
    }
    12% {
      transform: scale(0.7);
    }
  }

  @keyframes laTwinkle {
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

  @keyframes laBreath {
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

    .cover:first-child {
      transform: scale(1.14);
      box-shadow:
        0 0 0 2px #14131e,
        0 0 0 4px var(--accent);
    }
  }
</style>
