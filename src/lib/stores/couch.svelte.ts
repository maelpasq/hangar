// Mode manette : le « pilote » de l'interface. Il trouve ce qui peut prendre le focus dans la couche
// du dessus (écran, menu, fenêtre...), le déplace à la croix et traduit A, B, X, Y en gestes que
// les écrans de Hangar comprennent déjà. Aucun écran n'a donc de code propre à la manette.

import { tick } from 'svelte';
import { api, type PickKind } from '../api';
import { pickNext, type Box, type Dir } from '../util/spatial';
import { library } from './library.svelte';
import { runner } from './runner.svelte';
import { social } from './social.svelte';
import { ui } from './ui.svelte';
import type { PadAction } from './gamepad.svelte';

/** Couche qui reçoit les commandes, de la plus haute à la plus basse. */
export type Layer = 'picker' | 'menu' | 'modal' | 'launch' | 'panel' | 'screen';

type TextField = HTMLInputElement | HTMLTextAreaElement;

const FOCUSABLE = 'button, input, textarea, select, a[href], summary, [tabindex="0"]';
// Doublons des boutons Y (favori) et A, flèches de défilement à la souris, zone de recadrage (stick droit).
const SKIP = '.frame > .play, .card > .fav, .wrap > .arrow, [role="application"], [aria-hidden="true"], [data-pad-skip]';
const NO_TEXT = new Set(['checkbox', 'radio', 'range', 'file', 'button', 'submit', 'color']);

export function isText(el: Element | null): el is TextField {
  return el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && !NO_TEXT.has(el.type));
}

const press = (el: Element, key: string) => el.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));

class Couch {
  layer = $state<Layer>('screen');
  /** Jeu de l'élément choisi (data-game), pour le fond, X et Y. */
  gameId = $state<string | null>(null);
  /** L'élément choisi est un champ de texte (A : écrire). */
  onText = $state(false);
  /** Une jaquette du mode manette est choisie : A lance le jeu. */
  onTile = $state(false);
  /** Menu Hangar (panneau de droite). */
  menu = $state(false);
  /** Écran de recherche. */
  searching = $state(false);
  /** Champ rempli par le clavier à l'écran. */
  field = $state.raw<TextField | null>(null);
  picker = $state.raw<{ kind: PickKind; done: (path: string | null) => void } | null>(null);
  /** Manette ou flèches en main (faux : souris). */
  pad = $state(true);

  /** Dernier élément choisi par écran, pour le retrouver en revenant (fiche d'un jeu, fenêtre fermée). */
  private last = new Map<string, { el: HTMLElement; key: string | null }>();
  /** Dernier élément suivi par `track`. */
  private current: HTMLElement | null = null;
  private reduced = matchMedia('(prefers-reduced-motion: reduce)');

  reset(): void {
    this.menu = this.searching = false;
    this.field = null;
    this.picker?.done(null);
    this.picker = null;
    this.gameId = null;
    this.current = null;
    this.last.clear();
  }

  // ─── Couches ───

  private root(): HTMLElement | null {
    const q = (s: string) => [...document.querySelectorAll<HTMLElement>(s)].at(-1);
    const found: [Layer, HTMLElement | undefined][] = [
      ['picker', q('.couch-picker')],
      ['menu', ui.menu ? q('.menu[role="menu"]') : undefined],
      ['modal', ui.modal ? q('[role="dialog"][aria-modal="true"]:not(.couch-root, .launch, .couch-panel)') : undefined],
      ['launch', q('.launch')],
      ['panel', q('.couch-panel')],
      ['screen', q('.couch-root')]
    ];
    const top = found.find(([, el]) => el);
    if (!top) return null;
    this.layer = top[0];
    return top[1] ?? null;
  }

  /** Écran affiché : clé du souvenir du focus. */
  private place(): string {
    if (this.layer !== 'screen') return this.layer;
    if (this.searching) return 'search';
    return [ui.screen, ui.favOnly, ui.toInstall, ui.updates, ui.collection, ui.store, ui.screen === 'game' ? ui.gameId : '', social.chatWith].join('|');
  }

  private targets(root: HTMLElement): HTMLElement[] {
    const all = [...root.querySelectorAll<HTMLElement>(FOCUSABLE)];
    return all.filter(
      (el) =>
        !(el as HTMLButtonElement).disabled &&
        (el.tabIndex >= 0 || el.role === 'radio' || el.role === 'tab') &&
        !el.closest(SKIP) &&
        !(isText(el) && el.readOnly) &&
        el.offsetWidth > 1 &&
        el.checkVisibility({ visibilityProperty: true })
    );
  }

  private active(root: HTMLElement): HTMLElement | null {
    const a = document.activeElement;
    if (!(a instanceof HTMLElement) || a === root || a === document.body) return null;
    return root.contains(a) && this.targets(root).includes(a) ? a : null;
  }

  // ─── Focus ───

  focus(el: HTMLElement, fast = false): void {
    el.focus({ preventScroll: true });
    this.track(el);
    this.reveal(el, fast);
  }

  private reveal(el: HTMLElement, fast: boolean): void {
    const behavior = fast || this.reduced.matches ? 'auto' : 'smooth';
    const row = el.closest<HTMLElement>('[data-row]');
    if (row) {
      row.scrollIntoView({ block: 'start', behavior });
      const strip = el.parentElement!;
      strip.scrollTo({ left: el.offsetLeft - strip.clientWidth / 2 + el.offsetWidth / 2, behavior });
    } else el.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior });
  }

  /** Appelé à chaque changement de focus : souvenir, jeu choisi, aide du bas de l'écran. */
  track(el: Element | null): void {
    if (!(el instanceof HTMLElement)) return;
    const root = this.root();
    if (!root?.contains(el) || el === root) return;
    this.current = el;
    this.last.set(this.place(), { el, key: el.dataset.key ?? null });
    this.gameId = el.closest<HTMLElement>('[data-game]')?.dataset.game ?? null;
    this.onText = isText(el);
    this.onTile = el.classList.contains('ctile');
  }

  /** Remet le focus dans la couche du dessus s'il s'est perdu (écran changé, fenêtre fermée).
      `header` : à défaut d'autre chose, l'en-tête (sinon on attend, la page se charge peut-être). */
  ensure(header = false): HTMLElement | null {
    const root = this.root();
    if (!root) return null;
    const cur = this.active(root);
    if (cur) {
      if (cur !== this.current) this.track(cur);
      return cur;
    }
    if (!this.pad || this.field) return null;
    const all = this.targets(root);
    const past = this.last.get(this.place());
    const el =
      (past?.key ? all.find((x) => x.dataset.key === past.key) : undefined) ??
      all.find((x) => x === past?.el) ??
      all.find((x) => x.matches('.autofocus, [data-first]')) ??
      all.find((x) => x.matches('.page .play.large, .subnav .on')) ??
      // Recadrage : le stick et les gâchettes règlent l'image, il reste à enregistrer.
      (this.stage() ? all.find((x) => x.matches('.btn.primary')) : undefined) ??
      (this.layer === 'modal' ? all.find((x) => x.ariaLabel !== 'Fermer') : undefined) ??
      all.find((x) => !x.closest('.couch-root > header')) ??
      (header ? all[0] : undefined);
    this.gameId = null;
    this.onText = this.onTile = false;
    if (el) this.focus(el, true);
    return el ?? null;
  }

  private move(dir: Dir): void {
    const root = this.root();
    const from = this.ensure(true);
    if (!root || !from) return;
    // Liste déroulante ouverte : ses options suivent les flèches.
    if (from.getAttribute('aria-expanded') === 'true' && from.role === 'combobox') {
      if (dir === 'up' || dir === 'down') press(from, dir === 'up' ? 'ArrowUp' : 'ArrowDown');
      return;
    }
    // Curseur : gauche et droite le règlent.
    if (from instanceof HTMLInputElement && from.type === 'range' && (dir === 'left' || dir === 'right')) {
      const span = Number(from.max || 100) - Number(from.min || 0);
      from.value = String(Number(from.value) + (dir === 'left' ? -span : span) / 20);
      from.dispatchEvent(new Event('input', { bubbles: true }));
      from.dispatchEvent(new Event('change', { bubbles: true }));
      return;
    }
    const all = this.targets(root).filter((x) => x !== from);
    const zone = (el: Element) => el.closest('nav, aside, [data-zone]');
    const home = zone(from);
    const i = pickNext(rect(from), all.map(rect), dir, all.map((x) => zone(x) !== home));
    if (i >= 0) this.focus(all[i]);
    // Rien de plus bas ou de plus haut à choisir : le texte de la page défile quand même.
    else if (dir === 'up' || dir === 'down') this.scroll(dir === 'up' ? -0.4 : 0.4, true);
  }

  // ─── Défilement ───

  private scroller(): HTMLElement | null {
    const root = this.root();
    if (!root) return null;
    const can = (el: Element) => el.scrollHeight > el.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(el).overflowY);
    for (let el: Element | null = document.activeElement; el && root.contains(el); el = el.parentElement) if (can(el)) return el as HTMLElement;
    return [...root.querySelectorAll<HTMLElement>('*')].find(can) ?? null;
  }

  /** Défile de `pages` hauteurs d'écran. */
  scroll(pages: number, smooth: boolean): void {
    const s = this.scroller();
    s?.scrollBy({ top: pages * s.clientHeight, behavior: smooth && !this.reduced.matches ? 'smooth' : 'auto' });
  }

  private stage(): HTMLElement | null {
    return ui.modal ? document.querySelector<HTMLElement>('[role="application"]') : null;
  }

  private panned = 0;
  /** Stick droit : défile, ou déplace l'image à recadrer. */
  stick(x: number, y: number, dt: number): void {
    this.pad = true;
    const stage = this.stage();
    if (!stage) return this.scroll(y * dt * 0.0022, false);
    this.panned += dt;
    if (this.panned < 40) return;
    this.panned = 0;
    if (Math.abs(x) > 0.3) press(stage, x > 0 ? 'ArrowRight' : 'ArrowLeft');
    if (Math.abs(y) > 0.3) press(stage, y > 0 ? 'ArrowDown' : 'ArrowUp');
  }

  // ─── Boutons ───

  /** Message affiché qui propose une action (« Annuler », « Voir ») : le bouton Affichage la lance. */
  get notice() {
    return this.layer === 'screen' ? ui.toasts.filter((t) => t.action && !t.leaving).at(-1) : undefined;
  }

  /** Traite un bouton ; renvoie faux si l'écran doit s'en charger (onglets, gâchettes). */
  act(a: PadAction): boolean {
    this.pad = true;
    this.root();
    switch (a) {
      case 'up':
      case 'down':
      case 'left':
      case 'right':
        this.move(a);
        return true;
      case 'a':
        this.confirm();
        break;
      case 'b':
        this.back();
        break;
      case 'x':
        if (this.layer === 'screen' && this.gameId) ui.open(this.gameId), (this.searching = false);
        break;
      case 'y': {
        const id = this.gameId ?? (ui.screen === 'game' ? ui.gameId : null);
        if (this.layer === 'screen' && id) library.toggleFav(id);
        break;
      }
      case 'start':
        this.options();
        break;
      case 'select': {
        const t = this.notice;
        if (t) {
          t.action?.run();
          ui.dismiss(t.id);
        } else if (this.layer === 'screen' || this.layer === 'panel') this.menu = !this.menu;
        break;
      }
      case 'lt':
      case 'rt': {
        const stage = this.stage();
        if (stage) press(stage, a === 'lt' ? '-' : '+');
        else if (this.layer === 'screen') return false;
        else this.scroll(a === 'lt' ? -0.8 : 0.8, true);
        break;
      }
      default:
        return this.layer !== 'screen';
    }
    void tick().then(() => this.ensure());
    return true;
  }

  private confirm(): void {
    const el = this.ensure();
    if (!el) return;
    if (el.role === 'combobox' && el.getAttribute('aria-expanded') === 'true') press(el, 'Enter');
    else if (isText(el)) this.write(el);
    else el.click();
  }

  write(el: TextField): void {
    if (el.readOnly || el.disabled) return;
    el.focus();
    this.field = el;
  }

  /** Menu de l'élément choisi (le même que le clic droit), ou celui de Hangar. */
  options(): void {
    if (this.layer === 'panel') this.menu = false;
    else if (this.layer === 'menu') ui.menu = null;
    else if (this.layer === 'screen') {
      const el = this.ensure();
      if (el) press(el, 'ContextMenu');
      if (!ui.menu && ui.screen === 'game' && ui.gameId && el) {
        const r = el.getBoundingClientRect();
        ui.menu = { gameId: ui.gameId, x: r.left, y: r.bottom + 8 };
      }
      if (!ui.menu) this.menu = true;
    }
  }

  back(): void {
    const el = document.activeElement;
    if (el && el.role === 'combobox' && el.getAttribute('aria-expanded') === 'true') {
      press(el, 'Escape');
      return;
    }
    switch (this.layer) {
      case 'menu':
        ui.menu = null;
        return;
      case 'modal': {
        const root = this.root();
        if (root) press(root.contains(el) && el ? el : root, 'Escape');
        return;
      }
      case 'launch':
        if (runner.launching?.prompt) runner.answer(false);
        else runner.cancel();
        return;
      case 'panel':
        this.menu = false;
        return;
      case 'screen':
        if (this.searching) this.searching = false;
        else if (ui.screen === 'friends' && social.chatWith) social.chatWith = null;
        else if (ui.screen === 'game' || ui.screen === 'profile') ui.back();
        else if (ui.screen !== 'home') ui.home();
        else this.menu = true;
    }
  }

  // ─── Fichiers ───

  /** Ouvre l'explorateur du mode manette ; null si l'utilisateur annule. */
  pick(kind: PickKind): Promise<string | null> {
    this.picker?.done(null);
    return new Promise((resolve) => {
      this.picker = {
        kind,
        done: (path) => {
          this.picker = null;
          resolve(path);
        }
      };
    });
  }

  /** Champ « fichier » de la page (avatar, bannière) : rempli depuis l'explorateur. */
  async fill(input: HTMLInputElement): Promise<void> {
    const path = await this.pick('image');
    if (!path) return;
    try {
      const name = path.split(/[\\/]/).pop() ?? 'image';
      const ext = name.split('.').pop()?.toLowerCase();
      const type = ext === 'png' ? 'image/png' : ext === 'webp' ? 'image/webp' : 'image/jpeg';
      const files = new DataTransfer();
      files.items.add(new File([await api.readImage(path)], name, { type }));
      input.files = files.files;
      input.dispatchEvent(new Event('change', { bubbles: true }));
    } catch (e) {
      ui.toast(String(e), { error: true });
    }
  }
}

function rect(el: Element): Box {
  return el.getBoundingClientRect();
}

export const couch = new Couch();
