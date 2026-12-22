<script lang="ts">
  // Vitrine « linux » de la fenêtre des nouveautés : la version Linux, puis le mode manette complet.
  import Icon, { type IconName } from './Icon.svelte';

  interface Point {
    icon: IconName;
    title: string;
    text: string;
  }

  const linux: Point[] = [
    {
      icon: 'search',
      title: 'Tes jeux, trouvés',
      text: 'Steam et Proton, Heroic, Lutris, Bottles, itch et tes dossiers.'
    },
    {
      icon: 'play',
      title: 'Un clic pour jouer',
      text: 'Les jeux Windows (.exe) aussi, par umu, Wine ou Proton.'
    },
    {
      icon: 'package',
      title: 'Une AppImage',
      text: 'CachyOS, Arch, Fedora, Debian 13, Ubuntu 24.04 ou plus récents.'
    }
  ];

  const pad: Point[] = [
    {
      icon: 'gamepad',
      title: 'Sans clavier ni souris',
      text: 'Bibliothèque, amis, jeux web, ajout de jeux et paramètres.'
    },
    {
      icon: 'monitor',
      title: 'Pensé pour la télé',
      text: 'Grandes jaquettes, et une taille qui suit celle de ton écran.'
    },
    {
      icon: 'edit',
      title: "Clavier à l'écran",
      text: 'Pour chercher un jeu ou écrire à tes amis, accents compris.'
    }
  ];
</script>

{#snippet list(points: Point[], delay: number)}
  <ul class="list">
    {#each points as p, i (p.title)}
      <li style:animation-delay="{delay + i * 0.07}s">
        <span class="ico"><Icon name={p.icon} size={18} /></span>
        <span class="txt"><strong>{p.title}</strong><span>{p.text}</span></span>
      </li>
    {/each}
  </ul>
{/snippet}

<section class="pitch" aria-labelledby="pitch-linux">
  <p class="kicker"><span class="new">Nouveau</span>Linux</p>
  <h3 id="pitch-linux">Hangar arrive sur Linux</h3>
  <p class="lead">
    La version Linux a été entièrement refaite. Même Hangar que sous Windows et macOS, et ton compte y retrouve tes favoris,
    tes collections et ton temps de jeu.
  </p>
  {@render list(linux, 0.15)}
</section>

<section class="pitch second" aria-labelledby="pitch-pad">
  <p class="kicker"><span class="new">Nouveau</span>Windows, macOS et Linux</p>
  <h3 id="pitch-pad">Tout Hangar à la manette</h3>
  <p class="lead">
    Le mode manette devient complet : installe-toi dans le canapé, tu n'as plus besoin d'en sortir pour utiliser Hangar.
  </p>
  {@render list(pad, 0.3)}
</section>

<style>
  .pitch {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .kicker {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    font-weight: 600;
    color: var(--accent-text);
    animation: hgRise 0.45s var(--ease) both;
  }

  .new {
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--accent);
    color: #fff;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.6px;
    text-transform: uppercase;
    box-shadow: 0 0 18px var(--accent-glow);
  }

  h3 {
    font-size: 24px;
    font-weight: 750;
    letter-spacing: -0.5px;
    line-height: 1.15;
    color: var(--strong);
    animation: hgRise 0.5s 0.05s var(--ease) both;
  }

  .lead {
    color: var(--text-2);
    line-height: 1.5;
    font-size: 14px;
    animation: hgRise 0.5s 0.1s var(--ease) both;
  }

  /* Deuxième annonce : le mode manette, à égalité avec Linux. */
  .second {
    margin-top: 12px;
  }

  .list {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
    margin: 4px 0 0;
    padding: 0;
    list-style: none;
  }

  .list li {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 11px;
    border-radius: 14px;
    background: var(--surface-2);
    border: 1px solid var(--border-2);
    animation: hgRise 0.5s var(--ease) both;
    transition:
      border-color 0.2s,
      transform 0.2s var(--ease);
  }

  .list li:hover {
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
    transform: translateY(-2px);
  }

  .ico {
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    border-radius: 10px;
    color: var(--accent-text);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
  }

  .txt {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    font-size: 12px;
    line-height: 1.4;
    color: var(--text-3);
  }

  .txt strong {
    font-size: 13px;
    font-weight: 650;
    color: var(--text);
  }

  @media (max-width: 560px) {
    .list {
      grid-template-columns: 1fr;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .pitch *,
    .list li {
      animation: none !important;
      transition: none;
    }
  }
</style>
