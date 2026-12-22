<script lang="ts">
  // Notes de version : montrées une fois après chaque mise à jour de Hangar (et à la demande
  // depuis les Paramètres), pour que chacun sache ce qui a changé.
  import BadgesArt from '../components/BadgesArt.svelte';
  import BadgesPitch from '../components/BadgesPitch.svelte';
  import EpicArt from '../components/EpicArt.svelte';
  import EpicPitch from '../components/EpicPitch.svelte';
  import LinuxArt from '../components/LinuxArt.svelte';
  import LinuxPitch from '../components/LinuxPitch.svelte';
  import Modal from '../components/Modal.svelte';
  import SocialArt from '../components/SocialArt.svelte';
  import SocialPitch from '../components/SocialPitch.svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { library } from '../stores/library.svelte';
  import { social as friends } from '../stores/social.svelte';
  import { ui } from '../stores/ui.svelte';
  import { RELEASES, boldParts, notesBetween } from '../util/release-notes';

  /** `manual` : ouverte depuis les Paramètres, pas après une mise à jour. */
  let { version, since, manual = false }: { version: string; since: string | null; manual?: boolean } = $props();

  const notes = $derived(notesBetween(RELEASES, since, version));
  const updated = $derived(!manual);
  // Grosse mise à jour : vitrine illustrée en tête (la plus récente des notes montrées qui en a une).
  const spotlight = $derived(notes.find((r) => r.spotlight)?.spotlight ?? null);
  const social = $derived(spotlight === 'social');
  const badges = $derived(spotlight === 'badges');
  const epic = $derived(spotlight === 'epic');
  const linux = $derived(spotlight === 'linux');
  const rich = $derived(social || badges || epic || linux);

  function done() {
    if (!manual && library.state.lastVersion !== version) {
      library.state.lastVersion = version;
      library.save();
    }
    ui.modal = null;
  }

  function join() {
    done();
    if (cloud.status.connected) ui.friends();
    else void cloud.login();
  }

  function couch() {
    done();
    ui.big = true;
  }

  function myProfile() {
    done();
    if (cloud.status.connected && friends.me) ui.profile(friends.me);
    else void cloud.login();
  }
</script>

{#snippet art()}
  {#if badges}<BadgesArt />{:else if epic}<EpicArt />{:else if linux}<LinuxArt />{:else}<SocialArt />{/if}
{/snippet}

{#snippet text(text: string)}
  {#each boldParts(text) as p, i (i)}{#if p.bold}<strong>{p.text}</strong>{:else}{p.text}{/if}{/each}
{/snippet}

<Modal
  title={updated ? 'Hangar a été mis à jour' : 'Nouveautés de Hangar'}
  onclose={done}
  width={rich ? 620 : 540}
  maxHeight={rich ? 760 : 560}
  hero={rich ? art : undefined}
>
  {#if rich}
    {#if badges}<BadgesPitch />{:else if epic}<EpicPitch />{:else if linux}<LinuxPitch />{:else}<SocialPitch />{/if}
    <p class="all">Toutes les nouveautés</p>
  {/if}
  {#each notes as r (r.version)}
    <section class="rel" aria-label="Version {r.version}">
      <p class="ver"><span class="tag">Version {r.version}</span><span class="date">{r.date}</span></p>
      {#if r.intro}<p class="intro">{@render text(r.intro)}</p>{/if}
      {#each r.sections as s (s.title)}
        <h3>{s.title}</h3>
        <ul>
          {#each s.items as item, i (i)}<li>{@render text(item)}</li>{/each}
        </ul>
      {/each}
    </section>
  {/each}
  {#snippet footer()}
    {#if badges}
      <button class="btn" onclick={done}>{cloud.status.connected ? 'Fermer' : 'Plus tard'}</button>
      <button class="btn primary autofocus" onclick={myProfile}>
        {cloud.status.connected ? 'Voir mon profil' : 'Créer mon compte'}
      </button>
    {:else if social}
      <button class="btn" onclick={done}>{cloud.status.connected ? 'Fermer' : 'Plus tard'}</button>
      <button class="btn primary autofocus" onclick={join}>
        {cloud.status.connected ? 'Voir mes amis' : 'Créer mon compte'}
      </button>
    {:else if linux && !ui.big}
      <button class="btn" onclick={couch}>Essayer le mode manette</button>
      <button class="btn primary autofocus" onclick={done}>{updated ? "C'est parti" : 'Fermer'}</button>
    {:else}
      <button class="btn primary autofocus" onclick={done}>{updated ? "C'est parti" : 'Fermer'}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .all {
    margin-top: 6px;
    padding-top: 14px;
    border-top: 1px solid var(--border-2);
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.6px;
    text-transform: uppercase;
    color: var(--muted);
  }

  .rel {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .rel + .rel {
    padding-top: 14px;
    border-top: 1px solid var(--border-2);
  }

  .ver {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .tag {
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--accent);
    color: #fff;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.6px;
    text-transform: uppercase;
  }

  .date {
    font-size: 12.5px;
    color: var(--muted);
  }

  .intro {
    color: var(--text-2);
    line-height: 1.5;
  }

  h3 {
    margin-top: 4px;
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.6px;
    text-transform: uppercase;
    color: var(--muted);
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-left: 18px;
    list-style: disc;
    color: var(--text-3);
    line-height: 1.5;
    font-size: 13.5px;
  }

  strong {
    color: var(--text);
    font-weight: 600;
  }
</style>
