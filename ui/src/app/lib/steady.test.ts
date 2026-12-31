import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Steady } from './steady';
import { row } from './testing';

const working = (step?: string, began = 1) => row({ state: 'working', step, began });

describe('a steady status', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('keeps the last step until the next, never falling back', () => {
    const s = new Steady(() => {});
    expect(s.row(working()).step).toBeUndefined();
    expect(s.row(working('Reading')).step).toBe('Reading');
    vi.advanceTimersByTime(10_000);
    expect(s.row(working()).step).toBe('Reading');
  });

  it('changes at most every 3 seconds and ends on the newest', () => {
    const said: string[] = [];
    const s = new Steady((_, step) => said.push(step));
    s.row(working('one'));
    vi.advanceTimersByTime(500);
    expect(s.row(working('two')).step).toBe('one');
    vi.advanceTimersByTime(500);
    expect(s.row(working('three')).step).toBe('one');
    vi.advanceTimersByTime(1999);
    expect(said).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(said).toEqual(['three']);
    expect(s.row(working('four')).step).toBe('three');
    vi.advanceTimersByTime(3000);
    expect(said).toEqual(['three', 'four']);
  });

  it('shows other states at once and starts afresh with a new run', () => {
    const said: string[] = [];
    const s = new Steady((_, step) => said.push(step));
    s.row(working('one'));
    s.row(working('two'));
    expect(s.row(row({ state: 'failed' })).state).toBe('failed');
    vi.advanceTimersByTime(5000);
    expect(said).toEqual([]);
    s.row(working('one'));
    expect(s.row(working(undefined, 2)).step).toBeUndefined();
    expect(s.row(working('next', 2)).step).toBe('next');
  });
});
