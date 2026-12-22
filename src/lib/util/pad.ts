// Lecture d'une manette « standard » : boutons et stick gauche vers des actions, stick droit pour défiler.

export type PadAction = 'up' | 'down' | 'left' | 'right' | 'a' | 'b' | 'x' | 'y' | 'lb' | 'rb' | 'lt' | 'rt' | 'select' | 'start' | 'guide';

/** Disposition « standard » (Xbox, PlayStation, Switch Pro sous Chromium et WebKit). */
const BUTTONS: [number, PadAction][] = [
  [12, 'up'],
  [13, 'down'],
  [14, 'left'],
  [15, 'right'],
  [0, 'a'],
  [1, 'b'],
  [2, 'x'],
  [3, 'y'],
  [4, 'lb'],
  [5, 'rb'],
  [6, 'lt'],
  [7, 'rt'],
  [8, 'select'],
  [9, 'start'],
  // Bouton Xbox (Guide, PS, Home) : ouvre et ferme le mode manette.
  [16, 'guide']
];
export const REPEATS = new Set<PadAction>(['up', 'down', 'left', 'right']);
const DEAD_ZONE = 0.5;

/** Actions enfoncées sur une manette (croix + stick gauche). */
export function pressed(pad: Pick<Gamepad, 'buttons' | 'axes'>): Set<PadAction> {
  const out = new Set<PadAction>();
  for (const [i, a] of BUTTONS) if (pad.buttons[i]?.pressed) out.add(a);
  // Stick : seulement l'axe dominant, pour qu'un geste un peu en biais ne bouge pas en diagonale.
  const [x = 0, y = 0] = pad.axes;
  if (Math.abs(x) >= Math.abs(y)) {
    if (x < -DEAD_ZONE) out.add('left');
    if (x > DEAD_ZONE) out.add('right');
  } else {
    if (y < -DEAD_ZONE) out.add('up');
    if (y > DEAD_ZONE) out.add('down');
  }
  return out;
}

const STICK_REST = 0.2;

/** Stick droit : [x, y] de -1 à 1, zéro au repos. */
export function rightStick(pad: Pick<Gamepad, 'axes'>): [number, number] {
  const rest = (v = 0) => (Math.abs(v) < STICK_REST ? 0 : v);
  return [rest(pad.axes[2]), rest(pad.axes[3])];
}
