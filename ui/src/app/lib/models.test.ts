import { describe, expect, it } from 'vitest';
import {
  choices,
  found,
  type Group,
  grouped,
  jump,
  lately,
  matching,
  modelName,
  named,
  type Option,
} from './models';

describe('model names', () => {
  it('are the part after the last slash', () => {
    expect(modelName('deepseek/DeepSeek-V4-Pro')).toBe('DeepSeek-V4-Pro');
    expect(modelName('a/b/c-1')).toBe('c-1');
    expect(modelName('opus')).toBe('opus');
    expect(modelName('')).toBe('Default');
    expect(named([])).toEqual([{ id: '', name: 'Default' }]);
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

describe('what Default stands for', () => {
  it('is said as it is: the terminal’s, or the one named in Settings', () => {
    const of = (defaultModel?: string, harness: 'claude' | 'address' = 'claude') =>
      choices({ models: ['opus'], harness, defaultModel })[0]!.full;
    expect(of()).toBe('as in the terminal');
    expect(of('sonnet')).toBe('sonnet, set in Settings');
    expect(of(undefined, 'address')).toBeUndefined();
  });
});

describe('choosing a harness, an account and a model', () => {
  const models = ['opus', 'haiku'];
  const all = grouped(
    [
      { id: 'c', name: 'Claude', harness: 'claude', models },
      { id: 'x', name: 'Codex', harness: 'codex', models: ['gpt-6-luna'] },
      { id: 'a', name: 'myclaude', harness: 'claude', models },
      {
        id: 'cc',
        name: 'Command Code',
        harness: 'commandCode',
        models: ['z-ai/glm-5', 'claude-5'],
      },
    ],
    { claude: 'Claude', codex: 'Codex', commandCode: 'Command Code' },
  );
  const [claude, codex, command] = all as [Group, Group, Group];
  const ids = (list: Option[]) => list.map((o) => `${o.profile} ${o.id}`);

  it('puts the accounts of one harness together', () => {
    expect(all.map((g) => [g.name, g.accounts])).toEqual([
      ['Claude', 2],
      ['Codex', 1],
      ['Command Code', 1],
    ]);
    expect(ids(claude.options)).toEqual(['c ', 'c opus', 'c haiku', 'a ', 'a opus', 'a haiku']);
  });
  it('takes words of the account and the model together', () => {
    expect(ids(found(claude, 'mycl hai'))).toEqual(['a haiku']);
    expect(ids(found(claude, 'haiku'))).toEqual(['c haiku', 'a haiku']);
    expect(ids(found(command, 'glm 5'))).toEqual(['cc z-ai/glm-5']);
    expect(ids(found(claude, 'mycl def'))).toEqual(['a ']);
  });
  it('shows the harness that fits what is typed, and stays where it can', () => {
    expect(jump(all, claude, 'luna')).toBe(codex);
    expect(jump(all, claude, 'codex')).toBe(codex);
    expect(jump(all, codex, 'claude')).toBe(claude);
    expect(jump(all, codex, 'myclaude opus')).toBe(claude);
    expect(jump(all, command, 'claude')).toBe(command);
    expect(jump(all, codex, 'nothing')).toBe(codex);
    expect(jump(all, codex, ' ')).toBe(codex);
  });
  it('knows what was last used, where it is still there', () => {
    const rows = [
      { profile: 'c', chosen: 'opus', at: 1 },
      { profile: 'a', chosen: 'haiku', at: 3 },
      { profile: 'c', chosen: 'gone', at: 4 },
      { profile: 'x', chosen: 'gpt-6-luna', at: 5 },
      { profile: 'a', chosen: 'haiku', at: 2 },
    ];
    expect(ids(lately(claude, rows))).toEqual(['a haiku', 'c opus']);
    expect(lately(command, rows)).toEqual([]);
  });
});
