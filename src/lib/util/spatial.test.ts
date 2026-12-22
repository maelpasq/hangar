import { describe, expect, it } from 'vitest';
import { pickNext, type Box } from './spatial';

const box = (x: number, y: number, w = 100, h = 150): Box => ({ left: x, top: y, right: x + w, bottom: y + h });

describe('navigation à la croix', () => {
  // Grille de 3 colonnes, la dernière rangée incomplète.
  const grid = [box(0, 0), box(120, 0), box(240, 0), box(0, 180), box(120, 180)];

  it('reste dans la ligne et la colonne', () => {
    expect(pickNext(grid[0], grid, 'right')).toBe(1);
    expect(pickNext(grid[1], grid, 'down')).toBe(4);
    expect(pickNext(grid[4], grid, 'up')).toBe(1);
    expect(pickNext(grid[1], grid, 'left')).toBe(0);
  });

  it('dernière rangée incomplète : la case la plus proche', () => {
    expect(pickNext(grid[2], grid, 'down')).toBe(4);
  });

  it('bord de la grille : rien', () => {
    expect(pickNext(grid[2], grid, 'right')).toBe(-1);
    expect(pickNext(grid[0], grid, 'up')).toBe(-1);
  });

  it('une autre zone est atteinte même hors de la ligne, pas la même zone', () => {
    const nav = box(0, 600, 200, 40);
    const row = box(260, 0, 400, 40);
    expect(pickNext(nav, [row], 'right', [true])).toBe(0);
    expect(pickNext(nav, [row], 'right', [false])).toBe(-1);
  });

  it('ignore un bouton posé dans la jaquette', () => {
    const inner = box(60, 10, 30, 30);
    expect(pickNext(grid[0], [grid[0], inner, grid[3]], 'down')).toBe(2);
  });
});
