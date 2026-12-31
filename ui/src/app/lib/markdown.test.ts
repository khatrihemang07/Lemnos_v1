import { describe, expect, it } from 'vitest';
import { type Block, inline, parse, plain, tsv } from './markdown';

type Table = Extract<Block, { type: 'table' }>;
type List = Extract<Block, { type: 'list' }>;
const table = (s: string, writing = false) => parse(s, writing)[0] as Table;
const list = (s: string) => parse(s)[0] as List;
const types = (s: string, writing = false) => parse(s, writing).map((b) => b.type);
const cells = (row: ReturnType<typeof inline>[]) => row.map(plain);

describe('parse', () => {
  it('reads paragraphs, lists, headings and code', () => {
    const blocks = parse(
      '# Title\n\nSome **bold** and `code`.\n\n- a\n- b\n\n1. x\n2. y\n\n```ts\nconst a = 1;\n```',
    );
    expect(blocks.map((b) => b.type)).toEqual(['heading', 'paragraph', 'list', 'list', 'code']);
    expect(blocks[1]).toMatchObject({
      inline: [
        { type: 'text', text: 'Some ' },
        { type: 'strong', children: [{ type: 'text', text: 'bold' }] },
        { type: 'text', text: ' and ' },
        { type: 'code', text: 'code' },
        { type: 'text', text: '.' },
      ],
    });
    expect(blocks[3]).toMatchObject({ ordered: true });
    expect(blocks[4]).toEqual({ type: 'code', text: 'const a = 1;', lang: 'ts' });
  });
  it('keeps an unfinished code block while an answer is written', () => {
    expect(parse('```\nhalf')).toEqual([{ type: 'code', text: 'half', lang: '' }]);
  });
  it('keeps markup as text and links only to the web', () => {
    expect(parse('<img src=x onerror=alert(1)>')[0]).toMatchObject({
      inline: [{ type: 'text', text: '<img src=x onerror=alert(1)>' }],
    });
    expect(parse('[a](https://example.org/p) [b](javascript:alert(1))')[0]).toMatchObject({
      inline: [
        { type: 'link', text: 'a', href: 'https://example.org/p' },
        { type: 'text', text: ' [b](javascript:alert(1))' },
      ],
    });
    for (const s of ['<javascript:x>', '![p](data:text/html,x)', '[c](JAVASCRIPT:x)'])
      expect(inline(s).map((p) => p.type)).toEqual(['text']);
  });
  it('keeps a text that follows a list line', () => {
    expect(types('Notes:\n- a')).toEqual(['paragraph', 'list']);
    expect(types('Born in\n2024. It was')).toEqual(['paragraph']);
  });
});

describe('inline', () => {
  const shape = (s: string): string =>
    inline(s)
      .map((p) =>
        'children' in p && p.type !== 'link'
          ? `${p.type}(${p.children.map((c) => shapeOf(c))})`
          : shapeOf(p),
      )
      .join('');
  const shapeOf = (p: ReturnType<typeof inline>[number]): string =>
    p.type === 'text' ? p.text : `<${p.type}>${plain([p])}`;

  it('reads bold, italic, strikethrough, also inside one another', () => {
    expect(shape('**a `b`** _c_ ~~d~~ *e*')).toBe('strong(a ,<code>b) em(c) del(d) em(e)');
    expect(shape('***x***')).toBe('em(<strong>x)');
  });
  it('leaves signs that are not marks', () => {
    for (const s of ['2*3*4', 'a_b_c', '~5 minutes', 'a * b * c', 'snake__case__x', '**open'])
      expect(shape(s)).toBe(s);
    expect(shape('\\*not\\* this')).toBe('*not* this');
  });
  it('links bare addresses without the punctuation after them', () => {
    expect(inline('See https://example.org/a_(b). And (www.example.org), ok')).toMatchObject([
      { type: 'text', text: 'See ' },
      { type: 'link', href: 'https://example.org/a_(b)', bare: true },
      { type: 'text', text: '. And (' },
      { type: 'link', text: 'www.example.org', href: 'https://www.example.org' },
      { type: 'text', text: '), ok' },
    ]);
    expect(inline('**<https://example.org>**')).toMatchObject([
      { type: 'strong', children: [{ type: 'link', href: 'https://example.org' }] },
    ]);
    expect(inline('`https://example.org`')[0]!.type).toBe('code');
  });
});

describe('tables', () => {
  const sample =
    '| App | Memory | Notes |\n|:---|---:|:-:|\n| Notes | 1,130 MB | **big** |\n| Mail | 98 MB | |';
  it('reads head, alignment, cells and empty cells', () => {
    const t = table(sample);
    expect(t.type).toBe('table');
    expect(cells(t.head)).toEqual(['App', 'Memory', 'Notes']);
    expect(t.align).toEqual(['left', 'right', 'center']);
    expect(t.rows.map(cells)).toEqual([
      ['Notes', '1,130 MB', 'big'],
      ['Mail', '98 MB', ''],
    ]);
  });
  it('right aligns a column of numbers or sizes', () => {
    const t = table('a|size|n|mix\n-|-|-|-\nx|12 MB|3|4\ny|1.4 GB|-|four');
    expect(t.align).toEqual([undefined, 'right', 'right', undefined]);
    expect(t.numeric).toEqual([false, true, true, false]);
  });
  it('keeps escaped pipes and pipes in code, and evens out rows', () => {
    const t = table('a | b\n--- | ---\nx \\| y | `p | q`\nonly |\n1 | 2 | 3');
    expect(t.rows.map(cells)).toEqual([
      ['x | y', 'p | q'],
      ['only', ''],
      ['1', '2'],
    ]);
  });
  it('ends at a line without a pipe, and may follow a text', () => {
    expect(types('Here:\n|a|\n|-|\n|1|\nDone.')).toEqual(['paragraph', 'table', 'paragraph']);
    expect(types('a | b\nc | d')).toEqual(['paragraph']);
    expect(types('a | b\n---')).toEqual(['paragraph', 'rule']);
  });
  it('copies as tab-separated text', () => {
    expect(tsv(table(sample))).toBe('App\tMemory\tNotes\nNotes\t1,130 MB\tbig\nMail\t98 MB\t');
  });
  it('does not flicker while it is written', () => {
    const whole = 'Look:\n\n| a | b |\n|---|---|\n| 1 | 2 |';
    for (let n = 'Look:\n\n|'.length; n <= whole.length; n++) {
      const got = types(whole.slice(0, n), true);
      const divided = whole.slice(0, n).includes('|\n|-') || whole.slice(0, n).includes('|\n|---');
      expect(got, whole.slice(0, n)).toEqual(divided ? ['paragraph', 'table'] : ['paragraph']);
    }
    expect(types('| a |')).toEqual(['paragraph']);
  });
});

describe('lists', () => {
  it('nests by indentation and keeps start numbers', () => {
    const l = list('3. a\n   - b\n     1. c\n4. d\n  - e');
    expect(l).toMatchObject({ ordered: true, start: 3 });
    expect(l.items).toHaveLength(2);
    expect(l.items[0]!.blocks.map((b) => b.type)).toEqual(['paragraph', 'list']);
    expect((l.items[0]!.blocks[1] as List).items[0]!.blocks[1]).toMatchObject({ ordered: true });
    expect(l.items[1]!.blocks.map((b) => b.type)).toEqual(['paragraph', 'list']);
  });
  it('keeps paragraphs and code inside an item', () => {
    const l = list('- a\n\n  more\n\n  ```sh\n  ls\n\n    -l\n  ```\n\n- b\n\nAfter');
    expect(l.items).toHaveLength(2);
    expect(l.items[0]!.blocks).toMatchObject([
      { type: 'paragraph' },
      { type: 'paragraph' },
      { type: 'code', text: 'ls\n\n  -l', lang: 'sh' },
    ]);
    expect(types('- a\n\nAfter')).toEqual(['list', 'paragraph']);
  });
  it('reads task lists', () => {
    expect(list('- [ ] a\n- [x] b\n- c').items.map((i) => i.task)).toEqual([
      false,
      true,
      undefined,
    ]);
  });
});

describe('other blocks', () => {
  it('reads quotes, rules and heading levels', () => {
    expect(parse('> a\n> - b\n\n---\n* * *\n## Two ##\n### C#')).toMatchObject([
      { type: 'quote', blocks: [{ type: 'paragraph' }, { type: 'list' }] },
      { type: 'rule' },
      { type: 'rule' },
      { type: 'heading', level: 2, inline: [{ text: 'Two' }] },
      { type: 'heading', level: 3, inline: [{ text: 'C#' }] },
    ]);
  });
  it('reads tilde and longer fences', () => {
    expect(parse('````md\n```\nx\n```\n````\n~~~\n```\n~~~')).toEqual([
      { type: 'code', text: '```\nx\n```', lang: 'md' },
      { type: 'code', text: '```', lang: '' },
    ]);
  });
  it('holds back half a fence or marker while writing', () => {
    expect(types('a\n\n``', true)).toEqual(['paragraph']);
    expect(parse('```\nx\n``', true)).toMatchObject([{ text: 'x' }]);
    expect(types('- a\n-', true)).toEqual(['list']);
  });
});

describe('a very long answer', () => {
  const MB = 1 << 20;
  const fill = (s: string) => s.repeat(Math.ceil(MB / s.length));
  it('is read quickly, whatever it holds', () => {
    const nasty = [
      '**a ',
      '*a ',
      'a* ',
      '[',
      '![a](',
      '](https://x',
      '[a](https://x',
      '[a](https://x "',
      '`',
      '` `` ',
      '<https://',
      'www.',
      '~~a ',
      '_',
      '> ',
      '- ',
      '  ',
      '| ',
      '# ',
      '*a **b ',
      '(',
      'https://a(',
      ' #',
    ];
    const long = [
      ...nasty.map(fill),
      fill('- a\n  - b\n\n'),
      fill('| a | `b` |\n|---|---|\n'),
      `|a|\n|-|\n|${' '.repeat(MB)}x|`,
      `# a${' '.repeat(MB)}b`,
      `${'\n'.repeat(MB)}x`,
      `- a${'\n'.repeat(MB)}x`,
      Array.from({ length: 2000 }, (_, i) => `${' '.repeat(i)}- x`).join('\n'),
      `${'*a '.repeat(20000)}${'a* '.repeat(20000)}`,
    ];
    for (const [i, s] of long.entries()) {
      const began = performance.now();
      parse(s, true);
      expect(performance.now() - began, `${i}: ${JSON.stringify(s.slice(0, 20))}`).toBeLessThan(
        1500,
      );
    }
  }, 60_000);
});
