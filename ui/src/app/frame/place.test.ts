import { describe, expect, it } from 'vitest';
import { placeList } from './place';

describe('where the list of AIs opens', () => {
  it('opens below the field, shorter when there is little room', () => {
    expect(placeList({ top: 100, bottom: 170 }, 700, 620)).toEqual({ top: 178, height: 372 });
    expect(placeList({ top: 100, bottom: 170 }, 700, 500)).toEqual({ top: 178, height: 300 });
    expect(placeList({ top: 100, bottom: 320 }, 700, 500)).toEqual({ top: 328, height: 164 });
  });
  it('opens above a box at the foot of the window, under the window’s buttons', () => {
    expect(placeList({ top: 480, bottom: 590 }, 200, 620)).toEqual({ top: 272, height: 200 });
    expect(placeList({ top: 200, bottom: 590 }, 700, 620)).toEqual({ top: 36, height: 156 });
  });
});
