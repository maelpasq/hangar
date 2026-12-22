// Manette : l'API Gamepad du navigateur, traduite en actions (croix, A, B...) avec répétition.
// Le dernier écouteur abonné reçoit les actions (le mode manette passe devant l'app).

import { pressed, REPEATS, rightStick, type PadAction } from '../util/pad';
import { stir } from '../util/calm';
import { isLinux } from '../util/platform';
import { busy } from './busy.svelte';

export type { PadAction };

const REPEAT_DELAY = 380;
const REPEAT_EVERY = 110;
/** Linux, fenêtre sans le focus (un jeu devant) : la manette n'est relue que quatre fois par seconde. */
const BACKGROUND_EVERY = 250;

class Pad {
  connected = $state(false);
  private listeners: ((a: PadAction) => void)[] = [];
  /** Action enfoncée -> prochaine répétition (ms). */
  private held = new Map<PadAction, number>();
  private raf = 0;
  private slow: ReturnType<typeof setTimeout> | undefined;
  /** Start ignoré jusqu'à son relâchement (ms limite) : le bouton Xbox qui vient de ramener Hangar. */
  private skipStart = 0;
  /** Stick droit poussé : appelé à chaque image avec sa position (-1 à 1) et la durée écoulée (ms). */
  onStick: ((x: number, y: number, dt: number) => void) | null = null;
  /** Actions répétées en plus des directions tant qu'elles sont enfoncées (effacer au clavier à l'écran). */
  alsoRepeat = new Set<PadAction>();
  private last = 0;

  start(): () => void {
    const update = () => {
      this.connected = [...(navigator.getGamepads?.() ?? [])].some((p) => p?.connected);
      if (this.connected && !this.raf && !this.slow) this.raf = requestAnimationFrame(this.poll);
    };
    addEventListener('gamepadconnected', update);
    addEventListener('gamepaddisconnected', update);
    update();
    return () => {
      removeEventListener('gamepadconnected', update);
      removeEventListener('gamepaddisconnected', update);
      cancelAnimationFrame(this.raf);
      clearTimeout(this.slow);
      this.slow = undefined;
      this.raf = 0;
    };
  }

  /** Ignore Start (et Xbox) jusqu'à ce qu'il soit relâché, 3 s au plus. */
  ignoreStart(): void {
    this.skipStart = performance.now() + 3000;
  }

  /** Abonne un écouteur ; renvoie la fonction de désabonnement. */
  listen(cb: (a: PadAction) => void): () => void {
    this.listeners.push(cb);
    return () => (this.listeners = this.listeners.filter((x) => x !== cb));
  }

  private poll = (t: number) => {
    const now = new Set<PadAction>();
    let any = false;
    let stick: [number, number] = [0, 0];
    for (const p of navigator.getGamepads?.() ?? []) {
      if (!p?.connected) continue;
      any = true;
      for (const a of pressed(p)) now.add(a);
      const s = rightStick(p);
      if (s[0] || s[1]) stick = s;
    }
    // Hors focus, Chromium renvoie des manettes figées : on ignore.
    const focused = document.hasFocus();
    if (!focused) now.clear();
    const dt = Math.min(50, t - this.last);
    this.last = t;
    if (focused && (stick[0] || stick[1])) {
      stir();
      this.onStick?.(stick[0], stick[1], dt);
    }
    if (this.skipStart) {
      if (t > this.skipStart || (focused && !now.has('start') && !now.has('guide'))) this.skipStart = 0;
      else {
        now.delete('start');
        now.delete('guide');
      }
    }
    for (const a of [...this.held.keys()]) if (!now.has(a)) this.held.delete(a);
    for (const a of now) {
      const next = this.held.get(a);
      if (next === undefined) {
        this.held.set(a, REPEATS.has(a) || this.alsoRepeat.has(a) ? t + REPEAT_DELAY : Infinity);
        this.emit(a);
      } else if (t >= next) {
        this.held.set(a, t + REPEAT_EVERY);
        this.emit(a);
      }
    }
    this.connected = any;
    this.raf = 0;
    this.slow = undefined;
    if (!any) return;
    if (isLinux && !document.hasFocus()) this.slow = setTimeout(() => this.poll(performance.now()), BACKGROUND_EVERY);
    else this.raf = requestAnimationFrame(this.poll);
  };

  private emit(a: PadAction): void {
    // Un bouton de manette est un geste : ce qu'il déclenche peut afficher un chargement.
    busy.gesture(null);
    stir();
    this.listeners.at(-1)?.(a);
  }
}

export const gamepad = new Pad();
