// Linux : WebKitGTK recompose toute la fenêtre à chaque image d'une animation, même pour une
// pastille de 9 px. Les animations décoratives sans fin s'arrêtent donc quand personne ne regarde
// (fenêtre derrière un jeu, ou aucun geste depuis quelques secondes) et reprennent au premier geste.

const REST_AFTER = 5000;

/** Chargements : ils disent que l'app travaille et s'arrêtent d'eux-mêmes, on n'y touche pas. */
const LOADING = /(hgSpin|hgShimmer|hgSlide|hgGlow)$/;

/** Vrai pour une animation à mettre en pause : sans fin et décorative. */
export function isDecor(name: string | undefined, iterations: number | undefined): boolean {
  return !!name && iterations === Infinity && !LOADING.test(name);
}

let last = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let still = false;
let started = false;
const paused = new Set<Animation>();

function pause(list: Animation[]): void {
  for (const a of list) {
    if (a.playState !== 'running' || !isDecor((a as CSSAnimation).animationName, a.effect?.getTiming().iterations)) continue;
    a.pause();
    paused.add(a);
  }
}

function rest(): void {
  clearTimeout(timer);
  timer = undefined;
  still = true;
  pause(document.getAnimations());
}

function check(): void {
  const left = last + REST_AFTER - performance.now();
  if (left <= 0) rest();
  else timer = setTimeout(check, left);
}

/** Un geste (souris, clavier, manette) : les animations reprennent. */
export function stir(): void {
  if (!started || !document.hasFocus()) return;
  last = performance.now();
  if (still) {
    still = false;
    for (const a of paused) if (a.playState === 'paused') a.play();
    paused.clear();
  }
  timer ??= setTimeout(check, REST_AFTER);
}

export function startCalm(): void {
  started = true;
  for (const e of ['pointermove', 'pointerdown', 'wheel', 'keydown', 'focus']) addEventListener(e, stir, { passive: true, capture: true });
  addEventListener('blur', () => !document.hasFocus() && rest());
  // Une animation qui commence pendant le repos (partie lancée, page changée) s'arrête aussi.
  addEventListener('animationstart', (e) => still && e.target instanceof Element && pause(e.target.getAnimations({ subtree: true })));
  if (document.hasFocus()) stir();
  else rest();
}
