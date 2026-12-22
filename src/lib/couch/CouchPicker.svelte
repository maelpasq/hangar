<script lang="ts">
  // Explorateur de fichiers du mode manette : remplace la boîte du système, inutilisable à la manette.
  import { tick } from 'svelte';
  import { api, type Listing, type PickKind } from '../api';
  import Icon from '../components/Icon.svelte';
  import { gamepad, type PadAction } from '../stores/gamepad.svelte';
  import { couch } from '../stores/couch.svelte';

  let { kind, done }: { kind: PickKind; done: (path: string | null) => void } = $props();

  const TITLES: Record<PickKind, string> = { exe: 'Choisir le jeu', folder: 'Choisir un dossier de jeux', image: 'Choisir une image' };

  let here = $state.raw<Listing | null>(null);
  let error = $state('');
  let loading = false;
  let box = $state<HTMLElement>();

  async function open(path: string | null) {
    if (loading) return;
    loading = true;
    error = '';
    try {
      here = await api.browse(path, kind);
      // Au premier élément du dossier, pas aux boutons du bas.
      await tick();
      const first = box?.querySelector<HTMLElement>('.list button');
      if (first) couch.focus(first, true);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  async function choose(path: string) {
    try {
      done(await api.browsePick(path, kind));
    } catch (e) {
      error = String(e);
    }
  }

  /** B : dossier parent, puis les disques, puis annuler. */
  function up() {
    if (here?.path) void open(here.parent);
    else done(null);
  }

  // svelte-ignore state_referenced_locally
  void open(null);

  $effect(() =>
    gamepad.listen((a: PadAction) => {
      if (a === 'b') up();
      else if (a === 'guide') done(null);
      else if (a === 'x' && kind === 'folder' && here?.path) void choose(here.path);
      else couch.act(a);
    })
  );

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || !e.isTrusted) return;
    e.preventDefault();
    e.stopPropagation();
    up();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="couch-picker" role="dialog" aria-modal="true" aria-label={TITLES[kind]} tabindex="-1" {onkeydown}>
  <div class="box" bind:this={box}>
    <h2>{TITLES[kind]}</h2>
    <p class="path">{here?.path ?? 'Disques et dossiers courants'}</p>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    {#key here}
      <div class="list">
        {#each here?.entries ?? [] as e, i (e.path)}
          <button data-first={i === 0 ? '' : undefined} onclick={() => (e.dir ? open(e.path) : choose(e.path))}>
            <Icon name={e.dir ? 'folder' : kind === 'image' ? 'image' : 'play'} size={19} />
            <span>{e.name}</span>
            {#if e.dir}<Icon name="chevronRight" size={16} />{/if}
          </button>
        {:else}
          {#if here}<p class="none">Rien à choisir dans ce dossier.</p>{/if}
        {/each}
      </div>
    {/key}
    <div class="foot">
      <button class="btn" onclick={() => done(null)}>Annuler</button>
      {#if here?.path}<button class="btn" onclick={up}><Icon name="back" size={16} />Dossier parent</button>{/if}
      {#if kind === 'folder' && here?.path}
        <button class="btn primary" onclick={() => here?.path && choose(here.path)}><b aria-hidden="true">X</b>Choisir ce dossier</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .couch-picker {
    position: fixed;
    inset: 0;
    z-index: 110;
    display: grid;
    place-items: center;
    background: rgb(5 6 9 / 0.7);
    outline: none;
    animation: hgFade 0.18s both;
  }

  .box {
    width: min(760px, calc(100vw - 60px));
    height: min(620px, calc(100vh - 130px));
    display: flex;
    flex-direction: column;
    padding: 26px 26px 22px;
    border-radius: var(--r-section);
    background: var(--panel);
    box-shadow: 0 40px 100px rgb(0 0 0 / 0.6);
  }

  h2 {
    font-size: 22px;
    font-weight: 750;
    letter-spacing: -0.3px;
  }

  .path {
    margin: 4px 0 14px;
    font-size: 14px;
    color: var(--text-3);
    overflow-wrap: anywhere;
  }

  .err {
    margin-bottom: 10px;
    color: var(--danger-text);
    font-size: 14px;
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    margin: 0 -8px;
    padding: 6px 8px;
  }

  .list button {
    width: 100%;
    min-height: 46px;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 14px;
    border-radius: 11px;
    font-size: 15.5px;
    color: var(--text-soft);
    text-align: left;
    scroll-margin: 12px;
  }

  .list button:hover,
  .list button:focus {
    background: var(--surface-4);
    color: var(--strong);
  }

  .list span {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  b {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: #1971c2;
    font-size: 12px;
  }

  .none {
    padding: 30px 14px;
    color: var(--text-3);
  }

  .foot {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    padding-top: 16px;
  }
</style>
