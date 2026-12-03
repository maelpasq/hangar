<script lang="ts">
  // Carte « En jeu » de la barre latérale. Plusieurs jeux en cours : un clic ouvre la liste pour
  // choisir celui qui est montré (carte, Discord, amis).
  import { onMount } from 'svelte';
  import { library } from '../stores/library.svelte';
  import { runner } from '../stores/runner.svelte';
  import { ui } from '../stores/ui.svelte';
  import Cover from './Cover.svelte';
  import Icon from './Icon.svelte';

  let { rail = false }: { rail?: boolean } = $props();

  const game = $derived(library.get(runner.current));
  const games = $derived(runner.runningIds.map((id) => library.get(id)).filter((g) => !!g));
  const several = $derived(games.length > 1);
  const discord = $derived(!!ui.desktop?.presenceAvailable && library.state.prefs.discordPresence);

  let btn = $state<HTMLButtonElement>();
  let menu = $state<HTMLDivElement>();
  let open = $state(false);
  let pos = $state({ left: 0, bottom: 0 });

  // Plus qu'un jeu en cours : la liste se referme.
  $effect(() => {
    if (!several) open = false;
  });

  // Au-dessus de la carte, ou à sa droite en mode rail, calé sur son bas (positions relatives à
  // la barre latérale : la carte est près du bas de la fenêtre).
  $effect(() => {
    if (!open || !btn || !menu) return;
    const h = (btn.offsetParent as HTMLElement | null)?.clientHeight ?? 0;
    pos = rail
      ? { left: btn.offsetLeft + btn.offsetWidth + 10, bottom: h - btn.offsetTop - btn.offsetHeight }
      : { left: btn.offsetLeft, bottom: h - btn.offsetTop + 6 };
    (menu.querySelector<HTMLElement>('[aria-checked="true"]') ?? menu.querySelector<HTMLElement>('button'))?.focus({ preventScroll: true });
  });

  onMount(() => {
    // En capture : un élément de la page qui arrête l'événement n'empêche pas la fermeture.
    const close = (e: Event) => {
      const t = e.target;
      if (open && (!(t instanceof Node) || (!menu?.contains(t) && !btn?.contains(t)))) open = false;
    };
    window.addEventListener('pointerdown', close, true);
    window.addEventListener('blur', close);
    return () => {
      window.removeEventListener('pointerdown', close, true);
      window.removeEventListener('blur', close);
    };
  });

  function shut(refocus: boolean) {
    open = false;
    if (refocus) btn?.focus();
  }

  function onkeydown(e: KeyboardEvent) {
    if (!menu) return;
    const btns = [...menu.querySelectorAll<HTMLButtonElement>('button')];
    const i = btns.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === 'Escape' || e.key === 'Tab') {
      e.preventDefault();
      e.stopPropagation();
      shut(true);
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      btns[(i + 1) % btns.length]?.focus();
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      btns[(i - 1 + btns.length) % btns.length]?.focus();
    }
  }
</script>

{#if game}
  {@const time = runner.elapsed(game.id)}
  {@const more = several ? ` · ${games.length} jeux` : ''}
  <button
    bind:this={btn}
    class="run"
    class:rail
    onclick={() => (several ? (open = !open) : ui.open(game.id))}
    aria-label="En jeu : {library.name(game)}, {time}{several ? `, ${games.length} jeux en cours, choisir le jeu affiché` : ''}"
    aria-haspopup={several ? 'menu' : undefined}
    aria-expanded={several ? open : undefined}
    aria-controls={open ? 'running-menu' : undefined}
    title={rail ? `En jeu · ${time} · ${library.name(game)}${more}` : undefined}
  >
    <span class="thumb"><Cover {game} showName={false} eager /></span>
    {#if !rail}
      <span class="txt">
        <span class="lbl num"><span class="pulse dotg"></span>En jeu · {time}</span>
        <span class="nm">{library.name(game)}</span>
      </span>
      {#if several}<span class="count num" aria-hidden="true">{games.length}</span>{/if}
    {:else}
      <span class="pulse dotg abs"></span>
      {#if several}<span class="count num abs-count" aria-hidden="true">{games.length}</span>{/if}
    {/if}
  </button>
  {#if open}
    <div
      class="menu"
      class:rail
      id="running-menu"
      bind:this={menu}
      role="menu"
      tabindex="-1"
      aria-label={discord ? 'Jeu affiché sur Discord' : 'Jeu affiché'}
      style:left="{pos.left}px"
      style:bottom="{pos.bottom}px"
      {onkeydown}
      oncontextmenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      <div class="head">
        {#if discord}<Icon name="discord" size={14} />Affiché sur Discord{:else}Jeu affiché{/if}
      </div>
      {#each games as g (g.id)}
        {@const on = g.id === game.id}
        <button
          role="menuitemradio"
          aria-checked={on}
          class="opt"
          class:on
          onclick={() => {
            runner.show(g.id);
            shut(true);
          }}
        >
          <span class="mini"><Cover game={g} showName={false} eager /></span>
          <span class="txt">
            <span class="nm">{library.name(g)}</span>
            <span class="sub num">{runner.elapsed(g.id)}</span>
          </span>
          {#if on}<span class="ok"><Icon name="check" size={15} stroke={2.2} /></span>{/if}
        </button>
      {/each}
      <div class="sep" role="separator"></div>
      <button
        role="menuitem"
        class="act"
        onclick={() => {
          shut(false);
          ui.open(game.id);
        }}
      >
        <Icon name="external" size={15} />Ouvrir la fiche du jeu
      </button>
    </div>
  {/if}
{/if}

<style>
  .run {
    position: relative;
    margin-top: 12px;
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 10px;
    border-radius: 14px;
    background: rgba(52, 211, 153, 0.08);
    border: 1px solid rgba(52, 211, 153, 0.25);
    text-align: left;
    animation: hgIn 0.5s both;
    width: 100%;
  }

  .run.rail {
    justify-content: center;
    padding: 6px;
  }

  .thumb {
    position: relative;
    width: 34px;
    height: 48px;
    border-radius: 7px;
    overflow: hidden;
    flex-shrink: 0;
  }

  .txt {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    flex: 1;
  }

  .lbl {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 11px;
    font-weight: 600;
    color: var(--success-text);
    letter-spacing: 0.4px;
    text-transform: uppercase;
  }

  .dotg {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--success);
    flex-shrink: 0;
  }

  .abs {
    position: absolute;
    top: 6px;
    right: 6px;
  }

  .nm {
    font-size: 13.5px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Nombre de jeux en cours, quand il y en a plusieurs. */
  .count {
    flex-shrink: 0;
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    display: grid;
    place-items: center;
    border-radius: 10px;
    background: rgba(52, 211, 153, 0.16);
    color: var(--success-text);
    font-size: 11px;
    font-weight: 700;
  }

  .abs-count {
    position: absolute;
    bottom: 3px;
    right: 3px;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    font-size: 10px;
    background: var(--success);
    color: #06281c;
  }

  .menu {
    position: absolute;
    z-index: 10;
    width: 236px;
    padding: 6px;
    background: rgb(var(--popover) / 0.86);
    backdrop-filter: blur(30px) saturate(1.4);
    border: 1px solid var(--border-3);
    border-radius: 14px;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.6);
    animation: hgPopIn 0.16s var(--ease) both;
    transform-origin: bottom left;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 6px 10px 8px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.4px;
    text-transform: uppercase;
    color: var(--muted);
  }

  .sep {
    height: 1px;
    margin: 4px 6px;
    background: var(--border-1);
  }

  .menu button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    border-radius: 9px;
    color: var(--text-soft);
    text-align: left;
  }

  .opt {
    padding: 6px 10px 6px 6px;
  }

  .act {
    height: 36px;
    padding: 0 12px;
    font-size: 13.5px;
  }

  .menu button:hover,
  .menu button:focus-visible {
    background: var(--surface-3);
    color: var(--strong);
    outline: none;
  }

  .opt.on {
    color: var(--strong);
  }

  .mini {
    position: relative;
    width: 26px;
    height: 36px;
    border-radius: 5px;
    overflow: hidden;
    flex-shrink: 0;
  }

  .opt .nm {
    font-size: 13px;
  }

  .sub {
    font-size: 11.5px;
    color: var(--muted);
  }

  .ok {
    display: grid;
    color: var(--success-text);
    flex-shrink: 0;
  }
</style>
