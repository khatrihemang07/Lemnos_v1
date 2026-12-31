import { describe, expect, it } from 'vitest';
import { matching, modelName, named } from './models';

describe('model names', () => {
  it('are the part after the last slash', () => {
    expect(modelName('deepseek/DeepSeek-V4-Pro')).toBe('DeepSeek-V4-Pro');
    expect(modelName('a/b/c-1')).toBe('c-1');
    expect(modelName('opus')).toBe('opus');
    expect(modelName('')).toBe('Its own default');
    expect(named([])).toEqual([{ id: '', name: 'Its own default' }]);
    expect(modelName('odd/')).toBe('odd/');
  });
  it('say the full id only where two would look the same', () => {
    expect(named(['x/luna', 'y/luna', 'x/sol'])).toEqual([
      { id: 'x/luna', name: 'luna', full: 'x/luna' },
      { id: 'y/luna', name: 'luna', full: 'y/luna' },
      { id: 'x/sol', name: 'sol' },
    ]);
  });
  it('are found by any part of the id', () => {
    const list = named(['deepseek/DeepSeek-V4-Pro', 'z-ai/glm-5']);
    expect(matching(list, 'z-ai').map((m) => m.name)).toEqual(['glm-5']);
    expect(matching(list, ' v4 pro ').map((m) => m.name)).toEqual(['DeepSeek-V4-Pro']);
    expect(matching(list, 'nope')).toEqual([]);
  });
});
