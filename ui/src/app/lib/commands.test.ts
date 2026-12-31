import { describe, expect, it } from 'vitest';
import { type Command, find } from './commands';

const c = (title: string, words = ''): Command => ({
  id: title,
  group: 'Do',
  title,
  words,
  run() {},
});

describe('find', () => {
  it('ranks a title start above a word start, a part and a hint', () => {
    const list = [c('Open the news'), c('Stop everything', 'news'), c('New chat'), c('Renew it')];
    expect(find(list, 'new').map((x) => x.title)).toEqual([
      'New chat',
      'Open the news',
      'Renew it',
      'Stop everything',
    ]);
    expect(find(list, ' ')).toHaveLength(4);
    expect(find(list, 'zzz')).toEqual([]);
  });
});
