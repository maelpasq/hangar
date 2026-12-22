import { describe, expect, it } from 'vitest';
import { isDecor } from './calm';

describe('animations mises en pause au repos (Linux)', () => {
  it('arrête les animations décoratives sans fin', () => {
    expect(isDecor('hgPulse', Infinity)).toBe(true);
    expect(isDecor('svelte-1abc-hgAlertPulse', Infinity)).toBe(true);
  });
  it('laisse les chargements et les animations qui finissent', () => {
    expect(isDecor('hgSpin', Infinity)).toBe(false);
    expect(isDecor('svelte-1abc-hgSlide', Infinity)).toBe(false);
    expect(isDecor('hgRise', 1)).toBe(false);
    expect(isDecor(undefined, Infinity)).toBe(false);
  });
});
