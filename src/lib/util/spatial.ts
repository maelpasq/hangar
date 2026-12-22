// Navigation à la croix : l'élément le plus proche dans une direction, d'après les positions à l'écran.

export type Dir = 'up' | 'down' | 'left' | 'right';

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Chevauchement toléré entre deux voisins (bordures, jaquette agrandie). */
const SLACK = 8;

/**
 * Index du meilleur candidat dans `dir`, ou -1. À gauche et à droite, on reste sur la même ligne,
 * sauf vers une autre zone de l'écran (`far[i]`) : la fin d'une rangée ne saute pas ailleurs.
 */
export function pickNext(from: Box, boxes: Box[], dir: Dir, far: boolean[] = []): number {
  const horizontal = dir === 'left' || dir === 'right';
  // Tout est ramené à un déplacement vers la droite (ou le bas) : [début, fin] sur chaque axe.
  const main = (b: Box): [number, number] =>
    dir === 'right' ? [b.left, b.right] : dir === 'left' ? [-b.right, -b.left] : dir === 'down' ? [b.top, b.bottom] : [-b.bottom, -b.top];
  const cross = (b: Box): [number, number] => (horizontal ? [b.top, b.bottom] : [b.left, b.right]);
  const mid = ([a, b]: [number, number]) => (a + b) / 2;

  const fm = main(from);
  const fc = cross(from);
  let best = -1;
  let bestScore = Infinity;
  boxes.forEach((b, i) => {
    const m = main(b);
    const c = cross(b);
    if (m[0] < fm[1] - SLACK || mid(m) <= mid(fm)) return;
    const gap = Math.max(0, c[0] - fc[1], fc[0] - c[1]);
    if (horizontal && gap > 0 && !far[i]) return;
    const score = Math.max(0, m[0] - fm[1]) + gap * 2 + Math.abs(mid(c) - mid(fc)) * 0.2;
    if (score < bestScore) {
      bestScore = score;
      best = i;
    }
  });
  return best;
}
