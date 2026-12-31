import { describe, expect, it, vi } from 'vitest';
import { entries } from './native';

describe('entries', () => {
  it('numbers what can be chosen and keeps lines, checks and submenus', () => {
    const open = vi.fn();
    const pick = vi.fn();
    const runs: (() => void)[] = [];
    expect(
      entries(
        [
          { label: 'Open', run: open },
          '-',
          { label: 'Continue with', off: true, sub: [{ label: 'Opus', check: true, run: pick }] },
        ],
        runs,
      ),
    ).toEqual([
      { label: 'Open', enabled: true, id: 0 },
      {},
      {
        label: 'Continue with',
        enabled: false,
        items: [{ label: 'Opus', enabled: true, checked: true, id: 1 }],
      },
    ]);
    runs[1]!();
    expect(pick).toHaveBeenCalled();
  });
});
