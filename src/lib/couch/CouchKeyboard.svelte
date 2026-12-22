<script lang="ts">
  // Clavier à l'écran du mode manette (AZERTY). Le champ garde le focus : le clavier a son propre
  // curseur, et une vraie touche tapée au même moment va aussi dans le champ.
  import { onMount } from 'svelte';
  import Icon, { type IconName } from '../components/Icon.svelte';
  import { gamepad, type PadAction } from '../stores/gamepad.svelte';
  import { couch } from '../stores/couch.svelte';

  let props: { field: HTMLInputElement | HTMLTextAreaElement } = $props();
  // Un clavier par champ ({#key}) : gardé ici, il sert encore juste après la fermeture (Valider).
  // svelte-ignore state_referenced_locally
  const field = props.field;

  type Key = { k: string; w?: number; icon?: IconName; label?: string };
  const row = (s: string): Key[] => [...s].map((k) => ({ k }));

  const LETTERS: Key[][] = [
    row('1234567890'),
    row('azertyuiop'),
    row('qsdfghjklm'),
    row("wxcvbn,.'-"),
    [
      { k: 'shift', w: 1.5, label: 'Maj' },
      { k: 'alt', w: 1.5, label: 'é # @' },
      { k: ' ', w: 4, label: 'Espace' },
      { k: 'back', w: 1.5, label: 'Effacer' },
      { k: 'ok', w: 1.5, label: 'Valider' }
    ]
  ];
  const SYMBOLS: Key[][] = [row('éèêëàâçùûô'), row('îïœ@#&_/\\|'), row('()[]{}<>=+'), row('!?:;"*%€$°'), LETTERS[4]];

  let shift = $state(false);
  let alt = $state(false);
  let r = $state(1);
  let c = $state(0);
  const keys = $derived(alt ? SYMBOLS : LETTERS);

  const title = $derived.by(() => {
    const t = field.labels?.[0]?.textContent?.trim() || field.getAttribute('aria-label') || field.placeholder;
    return t || 'Écrire';
  });

  const show = (k: Key) => k.label ?? (shift ? k.k.toUpperCase() : k.k);

  function put(text: string) {
    if (field.maxLength >= 0 && field.value.length + text.length > field.maxLength) return;
    // Les champs e-mail et nombre n'ont pas de curseur : on écrit à la fin.
    if (field.selectionStart === null) field.value += text;
    else field.setRangeText(text, field.selectionStart, field.selectionEnd ?? field.selectionStart, 'end');
    changed();
  }

  function erase() {
    const a = field.selectionStart;
    const b = field.selectionEnd;
    if (a === null || b === null) field.value = field.value.slice(0, -1);
    else if (a !== b) field.setRangeText('', a, b, 'end');
    else if (a > 0) field.setRangeText('', a - 1, a, 'end');
    changed();
  }

  function changed() {
    field.dispatchEvent(new InputEvent('input', { bubbles: true }));
  }

  function caret(d: number) {
    if (field.selectionStart === null) return;
    const at = Math.max(0, Math.min(field.value.length, field.selectionStart + d));
    field.setSelectionRange(at, at);
  }

  function close() {
    couch.field = null;
  }

  /** Valider : comme Entrée au clavier (envoyer un message, enregistrer un formulaire). */
  function ok() {
    close();
    const go = field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
    if (go && field instanceof HTMLInputElement) field.form?.requestSubmit();
  }

  function hit(k: Key) {
    field.focus({ preventScroll: true });
    if (k.k === 'shift') shift = !shift;
    else if (k.k === 'alt') alt = !alt;
    else if (k.k === 'back') erase();
    else if (k.k === 'ok') ok();
    else {
      put(shift ? k.k.toUpperCase() : k.k);
      shift = false;
    }
  }

  /** Haut et bas gardent la position à l'écran, même entre des rangées de touches différentes. */
  function vertical(d: number) {
    const mid = (line: Key[], i: number) => {
      const total = line.reduce((n, k) => n + (k.w ?? 1), 0);
      return (line.slice(0, i).reduce((n, k) => n + (k.w ?? 1), 0) + (line[i].w ?? 1) / 2) / total;
    };
    const at = mid(keys[r], c);
    r = (r + d + keys.length) % keys.length;
    let best = 0;
    keys[r].forEach((_, i) => {
      if (Math.abs(mid(keys[r], i) - at) < Math.abs(mid(keys[r], best) - at)) best = i;
    });
    c = best;
  }

  function act(a: PadAction) {
    couch.pad = true;
    if (a === 'left') c = (c - 1 + keys[r].length) % keys[r].length;
    else if (a === 'right') c = (c + 1) % keys[r].length;
    else if (a === 'up') vertical(-1);
    else if (a === 'down') vertical(1);
    else if (a === 'a') hit(keys[r][c]);
    else if (a === 'x') erase();
    else if (a === 'y') put(' ');
    else if (a === 'lb') caret(-1);
    else if (a === 'rb') caret(1);
    else if (a === 'lt') shift = !shift;
    else if (a === 'rt') alt = !alt;
    else if (a === 'start') ok();
    else if (a === 'b' || a === 'select') close();
    else if (a === 'guide') couch.field = null;
  }

  onMount(() => {
    const off = gamepad.listen(act);
    gamepad.alsoRepeat = new Set<PadAction>(['x', 'lb', 'rb']);
    // Une fois l'écran resserré au-dessus du clavier.
    setTimeout(() => field.scrollIntoView({ block: 'nearest' }), 60);
    // Champ retiré de la page (fenêtre fermée) : le clavier se ferme avec lui.
    const t = setInterval(() => !field.isConnected && close(), 200);
    const onkeydown = (e: KeyboardEvent) => {
      if (!e.isTrusted || e.key !== 'Escape') return;
      e.preventDefault();
      e.stopPropagation();
      close();
    };
    addEventListener('keydown', onkeydown, true);
    return () => {
      off();
      gamepad.alsoRepeat = new Set();
      clearInterval(t);
      removeEventListener('keydown', onkeydown, true);
    };
  });
</script>

<div class="kb" role="group" aria-label="Clavier à l'écran">
  <div class="top">
    <span class="title">{title}</span>
    <span class="help">
      <span><b class="x">X</b>Effacer</span><span><b class="y">Y</b>Espace</span><span><b class="t">LT</b>Majuscule</span><span
        ><b class="t">RT</b>Accents et symboles</span
      ><span><b class="b">B</b>Fermer</span>
    </span>
  </div>
  {#each keys as line, ri (ri)}
    <div class="line">
      {#each line as k, ci (k.k)}
        <button
          tabindex="-1"
          class:on={r === ri && c === ci}
          class:lit={(k.k === 'shift' && shift) || (k.k === 'alt' && alt)}
          class:word={!!k.label}
          style:flex={k.w ?? 1}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => {
            r = ri;
            c = ci;
            hit(k);
          }}>{show(k)}</button
        >
      {/each}
    </div>
  {/each}
</div>

<style>
  .kb {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 120;
    padding: 14px max(24px, calc(50vw - 440px)) 18px;
    background: var(--panel);
    border-top: 1px solid var(--border-3);
    box-shadow: 0 -30px 80px rgb(0 0 0 / 0.5);
    animation: up 0.2s var(--ease) both;
  }

  @keyframes up {
    from {
      transform: translateY(30px);
      opacity: 0;
    }
  }

  .top {
    display: flex;
    align-items: center;
    gap: 20px;
    margin-bottom: 10px;
    font-size: 13.5px;
    color: var(--text-3);
  }

  .title {
    flex: 1;
    min-width: 0;
    font-weight: 650;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .help {
    display: flex;
    gap: 18px;
  }

  .help span {
    display: flex;
    align-items: center;
    gap: 7px;
  }

  b {
    min-width: 21px;
    height: 21px;
    padding: 0 5px;
    display: grid;
    place-items: center;
    border-radius: 11px;
    font-size: 11px;
    color: #fff;
  }

  .x {
    background: #1971c2;
  }
  .y {
    background: #b47d00;
  }
  .b {
    background: #c92a2a;
  }
  .t {
    border-radius: 6px;
    border: 1px solid var(--border-3);
    color: var(--text-3);
  }

  .line {
    display: flex;
    gap: 7px;
  }

  .line + .line {
    margin-top: 7px;
  }

  button {
    height: 44px;
    min-width: 0;
    border-radius: 10px;
    background: var(--surface-3);
    color: var(--text);
    font-size: 19px;
    font-weight: 550;
  }

  .word {
    font-size: 14px;
  }

  button:hover {
    background: var(--surface-4);
  }

  .lit {
    color: var(--accent-text);
    box-shadow: inset 0 0 0 2px var(--accent);
  }

  button.on {
    background: var(--accent);
    color: #fff;
  }

  @media (prefers-reduced-motion: reduce) {
    .kb {
      animation: none;
    }
  }
</style>
