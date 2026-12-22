<script lang="ts">
  // Menu Hangar du mode manette (bouton Vue, ou B sur l'accueil) : jeux en cours, écrans et actions.
  import { refreshAll } from '../actions';
  import { api } from '../api';
  import Cover from '../components/Cover.svelte';
  import Icon, { type IconName } from '../components/Icon.svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { couch } from '../stores/couch.svelte';
  import { library } from '../stores/library.svelte';
  import { runner } from '../stores/runner.svelte';
  import { social } from '../stores/social.svelte';
  import { ui } from '../stores/ui.svelte';
  import { updater } from '../stores/update.svelte';

  type Item = { label: string; icon: IconName; run: () => void; badge?: number };

  const running = $derived(runner.runningIds.map((id) => library.get(id)).filter((g) => !!g));

  const groups = $derived<Item[][]>([
    [
      { label: 'Accueil', icon: 'home', run: () => ui.home() },
      { label: 'Bibliothèque', icon: 'grid', run: () => ui.libraryAll() },
      { label: 'Rechercher', icon: 'search', run: () => (couch.searching = true) },
      ...(library.updates.length
        ? [{ label: 'Mises à jour', icon: 'refresh', badge: library.updates.length, run: () => ui.updatesList() } satisfies Item]
        : []),
      ...(cloud.status.connected
        ? [
            { label: 'Amis', icon: 'users', badge: social.badge, run: () => social.openFriends() } satisfies Item,
            { label: 'Mon profil', icon: 'user', run: () => ui.profile(social.me) } satisfies Item
          ]
        : []),
      ...(library.state.prefs.webGames ? [{ label: 'Jeux web', icon: 'globe', run: () => ui.webGames() } satisfies Item] : []),
      { label: 'Paramètres', icon: 'sliders', run: () => ui.settings() }
    ],
    [
      ...(updater.phase === 'available' ? [{ label: 'Mettre à jour Hangar', icon: 'download', run: () => updater.request() } satisfies Item] : []),
      { label: 'Ajouter un jeu', icon: 'plus', run: () => (ui.modal = { kind: 'add' }) },
      { label: 'Nouvelle collection', icon: 'layers', run: () => (ui.modal = { kind: 'collectionEdit' }) },
      { label: 'Actualiser la bibliothèque', icon: 'refresh', run: () => void refreshAll() },
      { label: 'Signaler un bug', icon: 'bug', run: () => (ui.modal = { kind: 'bug' }) }
    ],
    [
      { label: 'Quitter le mode manette', icon: 'monitor', run: () => ui.closeBig(true) },
      { label: 'Fermer Hangar', icon: 'logout', run: () => void api.win.close() }
    ]
  ]);

  function go(run: () => void) {
    couch.menu = false;
    couch.searching = false;
    run();
  }
</script>

<div class="veil" aria-hidden="true" onclick={() => (couch.menu = false)}></div>
<div class="couch-panel" role="dialog" aria-modal="true" aria-label="Menu Hangar">
  {#if running.length}
    <section aria-label="En jeu">
      {#each running as g, i (g.id)}
        <div class="run">
          <button class="back" data-first={i === 0 ? '' : undefined} onclick={() => go(() => void runner.resume(g.id))}>
            <span class="thumb"><Cover game={g} showName={false} eager /></span>
            <span class="txt">
              <span class="nm">{library.name(g)}</span>
              <span class="st num"><span class="pulse dotg"></span>Revenir au jeu · {runner.elapsed(g.id)}</span>
            </span>
          </button>
          <button class="stop" aria-label="Arrêter {library.name(g)}" onclick={() => go(() => (ui.modal = { kind: 'stop', gameId: g.id }))}
            ><Icon name="stop" size={18} /></button
          >
        </div>
      {/each}
    </section>
  {/if}
  {#each groups as items, i (i)}
    <section>
      {#each items as it (it.label)}
        <button class="item" onclick={() => go(it.run)}>
          <Icon name={it.icon} size={19} />{it.label}{#if it.badge}<span class="badge num">{it.badge}</span>{/if}
        </button>
      {/each}
    </section>
  {/each}
</div>

<style>
  .veil {
    position: absolute;
    inset: 0;
    z-index: 20;
    background: rgb(5 6 9 / 0.55);
    animation: hgFade 0.18s both;
  }

  .couch-panel {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    z-index: 21;
    width: 380px;
    padding: 20px 18px 70px;
    overflow-y: auto;
    scrollbar-width: none;
    background: var(--panel);
    box-shadow: -30px 0 80px rgb(0 0 0 / 0.45);
    animation: slide 0.22s var(--ease) both;
  }

  @keyframes slide {
    from {
      transform: translateX(40px);
      opacity: 0;
    }
  }

  section + section {
    margin-top: 10px;
    padding-top: 10px;
    border-top: 1px solid var(--border-2);
  }

  .item {
    width: 100%;
    height: 48px;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 16px;
    border-radius: 12px;
    font-size: 16px;
    font-weight: 550;
    color: var(--text-soft);
    text-align: left;
    scroll-margin: 20px 0 80px;
  }

  .item:hover,
  .item:focus {
    background: var(--surface-4);
    color: var(--strong);
  }

  .badge {
    margin-left: auto;
    min-width: 24px;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--accent);
    color: #fff;
    font-size: 12.5px;
    font-weight: 700;
    text-align: center;
  }

  .run {
    display: flex;
    gap: 8px;
  }

  .run + .run {
    margin-top: 8px;
  }

  .back {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 9px;
    border-radius: 14px;
    background: var(--surface-3);
    text-align: left;
  }

  .thumb {
    position: relative;
    flex: none;
    width: 44px;
    height: 66px;
    border-radius: 8px;
    overflow: hidden;
  }

  .txt {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .nm {
    font-size: 16px;
    font-weight: 650;
    color: var(--strong);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .st {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 13px;
    color: var(--success-text);
  }

  .dotg {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--success);
  }

  .stop {
    flex: none;
    width: 52px;
    display: grid;
    place-items: center;
    border-radius: 14px;
    background: var(--surface-3);
    color: var(--danger-text);
  }

  @media (prefers-reduced-motion: reduce) {
    .couch-panel,
    .veil {
      animation: none;
    }
  }
</style>
