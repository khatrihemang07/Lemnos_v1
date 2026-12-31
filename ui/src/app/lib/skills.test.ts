import { describe, expect, it } from 'vitest';
import { asSent, closest, firstSkill, narrowed, skillQuery } from './skills';

const list = [
  { name: 'review', description: 'Read a change and test it' },
  { name: 'tdd', description: 'Write the test first' },
  { name: 'test-driven', description: 'Red, green' },
];

describe('skills', () => {
  it('a path is not a skill', () => {
    expect(firstSkill('/tmp/a.txt')).toBeUndefined();
    expect(skillQuery('/tmp/a')).toBeUndefined();
    expect(skillQuery('/tdd x')).toBeUndefined();
    expect(skillQuery('/')).toBe('');
  });
  it('narrows by name first, then description', () => {
    expect(narrowed(list, 'te').map((s) => s.name)).toEqual(['test-driven', 'review', 'tdd']);
  });
  it('sends the skill only where the AI has it', () => {
    expect(asSent('/tdd write', list)).toEqual({ text: '/tdd write', skill: 'tdd' });
    expect(asSent('/gone write', list)).toEqual({ text: '/gone write' });
    expect(asSent('/gone write', list, 'gone')).toEqual({ text: 'gone write' });
    expect(asSent('/tmp/a.txt', list, 'tdd')).toEqual({ text: '/tmp/a.txt' });
  });
  it('offers the closest', () => {
    expect(closest(list, 'tdd2')).toBe('tdd');
    expect(closest(list, 'zzzzz')).toBeUndefined();
  });
});
