import { describe, expect, it } from 'vitest';
import { launcherDownload, launcherOpenable } from '../stores-meta';

describe('bouton « Ouvrir le launcher » des catégories', () => {
  it('tous les launchers sous Windows, pas les jeux locaux', () => {
    expect(launcherOpenable('ubisoft', false, false)).toBe(true);
    expect(launcherOpenable('xbox', false, false)).toBe(true);
    expect(launcherOpenable('local', false, false)).toBe(false);
    expect(launcherOpenable('manual', false, false)).toBe(false);
  });
  it('seulement les launchers natifs sous macOS et Linux', () => {
    expect(launcherOpenable('gog', true, false)).toBe(true);
    expect(launcherOpenable('ea', true, false)).toBe(false);
    expect(launcherOpenable('steam', false, true)).toBe(true);
    expect(launcherOpenable('epic', false, true)).toBe(true);
    expect(launcherOpenable('ubisoft', false, true)).toBe(false);
    expect(launcherDownload('gog', true)).toContain('heroic');
    expect(launcherDownload('gog', false)).toContain('gog.com');
  });
});
