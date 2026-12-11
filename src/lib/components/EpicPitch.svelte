<script lang="ts">
  // Vitrine « epic » de la fenêtre des nouveautés : Hangar suit le nouveau launcher Epic Games.
  import Icon, { type IconName } from './Icon.svelte';

  const points: { icon: IconName; title: string; text: string }[] = [
    {
      icon: 'check',
      title: 'Rien à faire',
      text: 'Hangar reconnaît tout seul le launcher Epic installé.'
    },
    {
      icon: 'grid',
      title: 'Tes jeux restent là',
      text: 'Installés ou non, avec leurs jaquettes, ton temps de jeu et tes favoris.'
    },
    {
      icon: 'refresh',
      title: 'Ancien ou nouveau',
      text: 'Tu peux passer au nouveau launcher quand tu veux : les deux marchent.'
    }
  ];
</script>

<section class="pitch" aria-labelledby="pitch-title">
  <p class="kicker"><span class="new">Nouveau</span>Epic Games</p>
  <h3 id="pitch-title">Epic Games a changé de launcher, Hangar a suivi</h3>
  <p class="lead">
    Epic Games a sorti un tout nouveau launcher. Hangar le prend déjà en charge : tes jeux Epic se lancent, se mettent à jour
    et se désinstallent depuis Hangar, comme avant.
  </p>
  <ul class="list">
    {#each points as p, i (p.title)}
      <li style:animation-delay="{0.15 + i * 0.07}s">
        <span class="ico"><Icon name={p.icon} size={18} /></span>
        <span class="txt"><strong>{p.title}</strong><span>{p.text}</span></span>
      </li>
    {/each}
  </ul>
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
