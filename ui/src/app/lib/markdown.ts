// A small markdown reader that answers with a tree, never with HTML, so nothing in an answer
// can become markup. It reads in one pass and never looks back far, so a long answer stays quick.

export type Inline =
  | { type: 'text' | 'code'; text: string }
  | { type: 'strong' | 'em' | 'del'; children: Inline[] }
  | {
      type: 'link';
      text: string;
      href: string;
      children: Inline[] /** Written as the address itself. */;
      bare?: boolean;
    };
export type Align = 'left' | 'center' | 'right' | undefined;
export type Item = { task?: boolean; blocks: Block[] };
export type Block =
  | { type: 'paragraph'; inline: Inline[] }
  | { type: 'heading'; level: number; inline: Inline[] }
  | { type: 'list'; ordered: boolean; start: number; items: Item[] }
  | { type: 'quote'; blocks: Block[] }
  | { type: 'table'; align: Align[]; numeric: boolean[]; head: Inline[][]; rows: Inline[][][] }
  | { type: 'code'; text: string; lang: string }
  | { type: 'rule' };

/** How far lists, quotes and marks may sit in one another; deeper is left as written. */
const DEEPEST = 8;
const LONGEST_ADDRESS = 4096;
const SCHEME = /^(?:https?:\/\/|mailto:)./;
const PUNCT = /[\p{P}\p{S}]/u;
const WORD = /[\p{L}\p{N}]/u;
const SPACE = /\s/;
const BARE = /https?:\/\/|www\./y;

export const plain = (parts: Inline[]): string =>
  parts.map((p) => ('children' in p ? plain(p.children) : p.text)).join('');

/** Every run of backticks, so that the one closing a code span is found without searching. */
function ticks(s: string): (from: number, length: number) => number {
  const runs = new Map<number, { at: number[]; next: number }>();
  for (let i = s.indexOf('`'); i >= 0; i = s.indexOf('`', i)) {
    const from = i;
    while (s[i] === '`') i++;
    const list = runs.get(i - from);
    if (list) list.at.push(from);
    else runs.set(i - from, { at: [from], next: 0 });
  }
  // Asked for places that only go forward.
  return (from, length) => {
    const list = runs.get(length);
    if (!list) return -1;
    while (list.next < list.at.length && list.at[list.next]! < from) list.next++;
    return list.at[list.next] ?? -1;
  };
}

/** Where a written address ends: not at the full stop or bracket of the sentence around it. */
function addressEnd(s: string, from: number, inBrackets: boolean): number {
  let end = from;
  const open = { ')': 0, ']': 0, '}': 0 };
  for (; end < s.length; end++) {
    const c = s[end]!;
    if (SPACE.test(c) || c === '<' || c === '`' || (inBrackets && c === ']')) break;
    if (c === '(') open[')']--;
    else if (c === '[') open[']']--;
    else if (c === '{') open['}']--;
    else if (c === ')' || c === ']' || c === '}') open[c]++;
  }
  while (end > from) {
    const c = s[end - 1]!;
    if ('.,:;!?\'"*_~'.includes(c)) end--;
    else if ((c === ')' || c === ']' || c === '}') && open[c] > 0) {
      open[c]--;
      end--;
    } else break;
  }
  return end;
}

/** `(address)` or `(address "title")` from `at`, and where it ends. */
function target(s: string, at: number): { href: string; end: number } | null {
  let i = at + 1;
  while (s[i] === ' ') i++;
  const from = i;
  // Nothing else is read further, so that a line full of brackets stays quick.
  if (!SCHEME.test(s.slice(s[i] === '<' ? i + 1 : i, i + 10))) return null;
  let depth = 0;
  for (; i < s.length && i - from < LONGEST_ADDRESS; i++) {
    const c = s[i]!;
    if (SPACE.test(c) || (c === ']' && s[i + 1] === '(')) break;
    if (c === '(') depth++;
    else if (c === ')') {
      if (!depth) break;
      depth--;
    }
  }
  let href = s.slice(from, i);
  if (href.startsWith('<') && href.endsWith('>')) href = href.slice(1, -1);
  while (s[i] === ' ') i++;
  if (s[i] === '"') {
    const limit = i + 300;
    for (i++; i < s.length && i < limit && s[i] !== '"' && s[i] !== '\n'; i++);
    if (s[i++] !== '"') return null;
    while (s[i] === ' ') i++;
  }
  return s[i] === ')' && SCHEME.test(href) ? { href, end: i + 1 } : null;
}

type Piece = { node: Inline; depth: number };
type Mark = { at: number; left: number; close: boolean };

export function inline(s: string): Inline[] {
  const out: Piece[] = [];
  const marks: Record<'*' | '_' | '~', Mark[]> = { '*': [], _: [], '~': [] };
  const brackets: { at: number; image: boolean }[] = [];
  const closing = ticks(s);
  let words = 0;
  let i = 0;

  const text = (t: string): Piece => ({ node: { type: 'text', text: t }, depth: 0 });
  const flush = (to: number) => {
    if (to > words) out.push(text(s.slice(words, to)));
  };
  const skip = (to: number) => {
    i = words = to;
  };
  /** Takes what stands after `at` out of the line, to be put inside something. */
  const take = (at: number) => {
    const inner = out.splice(at);
    for (const list of Object.values(marks))
      while (list.length && list.at(-1)!.at >= at) list.pop();
    let depth = 0;
    for (const p of inner) depth = Math.max(depth, p.depth);
    return { children: inner.map((p) => p.node), depth: depth + 1 };
  };
  const link = (href: string, label: string, bare: boolean) =>
    out.push({
      node: {
        type: 'link',
        text: label,
        href,
        children: [{ type: 'text', text: label }],
        ...(bare && { bare }),
      },
      depth: 1,
    });

  while (i < s.length) {
    const c = s[i]!;
    if (c === '\\') {
      const next = s[i + 1] ?? '';
      // A backslash before a sign writes the sign; at a line's end it only breaks the line.
      if (next === '\n' || (next && next < '\x7f' && PUNCT.test(next))) {
        flush(i);
        words = i + 1;
        i += 2;
      } else i++;
    } else if (c === '`') {
      let n = 1;
      while (s[i + n] === '`') n++;
      const end = closing(i + n, n);
      if (end < 0) i += n;
      else {
        flush(i);
        let code = s.slice(i + n, end).replaceAll('\n', ' ');
        if (code.startsWith(' ') && code.endsWith(' ') && code.trim()) code = code.slice(1, -1);
        out.push({ node: { type: 'code', text: code }, depth: 0 });
        skip(end + n);
      }
    } else if (c === '*' || c === '_' || c === '~') {
      let n = 1;
      while (s[i + n] === c) n++;
      const before = s[i - 1] ?? ' ';
      const after = s[i + n] ?? ' ';
      let opens =
        !SPACE.test(after) && (!PUNCT.test(after) || SPACE.test(before) || PUNCT.test(before));
      let closes =
        !SPACE.test(before) && (!PUNCT.test(before) || SPACE.test(after) || PUNCT.test(after));
      // Inside a word these are part of it: a_b, 2*3.
      if (c === '_' || (c === '*' && n === 1)) {
        opens &&= !WORD.test(before);
        closes &&= !WORD.test(after);
      }
      if (c === '~' && n !== 2) opens = closes = false;
      flush(i);
      let left = n;
      const open = marks[c];
      while (closes && left && open.length) {
        const mark = open.at(-1)!;
        const use = left > 1 && mark.left > 1 ? 2 : 1;
        const inner = take(mark.at + 1);
        if (!inner.children.length || inner.depth > DEEPEST) {
          for (const node of inner.children) out.push({ node, depth: inner.depth - 1 });
          // Nothing earlier may close around this, or it would be gone through again and again.
          for (const list of Object.values(marks)) list.length = 0;
          break;
        }
        const type = c === '~' ? 'del' : use === 2 ? 'strong' : 'em';
        left -= use;
        mark.left -= use;
        const made: Piece = { node: { type, children: inner.children }, depth: inner.depth };
        if (mark.left) {
          out[mark.at] = text(c.repeat(mark.left));
          out.push(made);
        } else {
          open.pop();
          out[mark.at] = made;
        }
      }
      if (left) {
        if (opens) open.push({ at: out.length, left, close: closes });
        out.push(text(c.repeat(left)));
      }
      skip(i + n);
    } else if (c === '[' || (c === '!' && s[i + 1] === '[')) {
      flush(i);
      const image = c === '!';
      brackets.push({ at: out.length, image });
      out.push(text(image ? '![' : '['));
      skip(i + (image ? 2 : 1));
    } else if (c === ']' && brackets.length) {
      const from = brackets.pop()!;
      const to = s[i + 1] === '(' ? target(s, i + 1) : null;
      if (!to) i++;
      else {
        flush(i);
        const inner = take(from.at + 1);
        out.pop();
        // A picture is never fetched: it is a link to it.
        const label = plain(inner.children) || to.href;
        const children =
          inner.children.length && inner.depth <= DEEPEST
            ? inner.children
            : [{ type: 'text' as const, text: label }];
        out.push({
          node: { type: 'link', text: label, href: to.href, children: unlinked(children) },
          depth: Math.min(inner.depth, DEEPEST),
        });
        brackets.length = 0;
        skip(to.end);
      }
    } else if (c === '<' && (s.startsWith('<http', i) || s.startsWith('<mailto:', i))) {
      let end = i + 1;
      while (
        end < s.length &&
        end - i < LONGEST_ADDRESS &&
        s[end] !== '>' &&
        s[end] !== '<' &&
        !SPACE.test(s[end]!)
      )
        end++;
      const href = s.slice(i + 1, end);
      if (s[end] === '>' && SCHEME.test(href)) {
        flush(i);
        link(href, href, true);
        skip(end + 1);
      } else i++;
    } else if ((c === 'h' || c === 'w') && !WORD.test(s[i - 1] ?? ' ')) {
      BARE.lastIndex = i;
      const start = BARE.exec(s)?.[0];
      const end = start ? addressEnd(s, i, brackets.length > 0) : 0;
      if (start && end > i + start.length) {
        flush(i);
        const written = s.slice(i, end);
        link(c === 'w' ? `https://${written}` : written, written, true);
        skip(end);
      } else i++;
    } else i++;
  }
  flush(s.length);
  return joined(out.map((p) => p.node));
}

/** A link holds no other link. */
const unlinked = (parts: Inline[]): Inline[] =>
  parts.flatMap((p): Inline[] => {
    if (p.type === 'link') return unlinked(p.children);
    return 'children' in p ? [{ type: p.type, children: unlinked(p.children) }] : [p];
  });

/** Words that ended up side by side become one piece. */
function joined(parts: Inline[]): Inline[] {
  const out: Inline[] = [];
  let words = '';
  const flush = () => {
    if (words) out.push({ type: 'text', text: words });
    words = '';
  };
  for (const p of parts) {
    if (p.type === 'text') words += p.text;
    else {
      flush();
      out.push('children' in p ? { ...p, children: joined(p.children) } : p);
    }
  }
  flush();
  return out;
}

// Looked for anywhere in a link's words, so each needs only the shortest thing that shows it.
const ADDRESS = /(?:https?:\/\/|mailto:|www\.)\S|[\p{L}\p{N}-]\.\p{L}{2}|\d(?:\.\d+){3}/iu;
const bare = (s: string) =>
  s
    .trim()
    .replace(/^(https?:\/\/|mailto:)/i, '')
    .replace(/\/$/, '')
    .toLowerCase();

/** Where a link really goes, and whether its words look like some other address. */
export function destination(
  text: string,
  href: string,
  written = false,
): { real: string; misleads: boolean } {
  let real = href;
  let host = '';
  try {
    // Look-alike letters in a name are spelled out.
    const url = new URL(href);
    real = url.href;
    host = url.hostname;
  } catch {
    // Shown as written.
  }
  // An address written out already says where it goes, unless its name is spelled otherwise.
  if (written) return { real, misleads: !text.toLowerCase().includes(host) };
  return { real, misleads: ADDRESS.test(text) && bare(text) !== bare(real) };
}

/** A table row's cells. `\|` and a bar inside code are part of the cell. */
function split(line: string): string[] {
  const s = line.trim();
  const closing = ticks(s);
  const cells: string[] = [];
  let cell = '';
  let from = 0;
  let i = 0;
  let edge = false;
  while (i < s.length) {
    const c = s[i];
    if (c === '\\' && s[i + 1] === '|') {
      cell += s.slice(from, i);
      from = i + 1;
      i += 2;
    } else if (c === '\\') i += 2;
    else if (c === '`') {
      let n = 1;
      while (s[i + n] === '`') n++;
      const end = closing(i + n, n);
      if (end < 0) i += n;
      else {
        cell += s.slice(from, i) + s.slice(i, end + n).replaceAll('\\|', '|');
        from = i = end + n;
      }
    } else if (c === '|') {
      if (i) cells.push((cell + s.slice(from, i)).trim());
      cell = '';
      from = ++i;
      edge = i === s.length;
    } else i++;
  }
  if (!edge) cells.push((cell + s.slice(from)).trim());
  return cells;
}

const DIVIDER = /^:?-+:?$/;
function dividers(line: string): Align[] | null {
  const cells = split(line);
  if (!cells.length || !cells.every((c) => DIVIDER.test(c))) return null;
  return cells.map((c) => {
    const right = c.endsWith(':');
    if (c.startsWith(':')) return right ? 'center' : 'left';
    return right ? 'right' : undefined;
  });
}

const HALF_DIVIDER = /^[ \t|:-]*$/;
/** The head and alignment of a table starting at `i`, if one does. */
function tableAt(
  lines: string[],
  i: number,
  writing: boolean,
): { head: string[]; align: Align[] } | null {
  const line = lines[i]!;
  const under = lines[i + 1];
  if (under === undefined || !line.includes('|') || !under.includes('|')) return null;
  const head = split(line);
  // Still being written, the row under the head may not have all its columns yet.
  if (
    writing &&
    i + 2 === lines.length &&
    line.trimStart().startsWith('|') &&
    HALF_DIVIDER.test(under) &&
    under.includes('-')
  )
    return { head, align: split(under).map(() => undefined) };
  const align = dividers(under);
  return align && align.length === head.length ? { head, align } : null;
}

const NUMBER =
  /^[~≈<>]?\s?[+\-−]?[$€£₹]?\d[\d,.]*(?:\s?(?:%|[KMGTP]i?B|[kmgt]b|B|ms|s|min|h|x|×|k|M|bn))?$/;
const NOTHING = /^(?:|-|–|—|n\/a)$/i;

function makeTable(head: string[], align: Align[], rows: string[][]): Block {
  const width = head.length;
  const even = rows.map((r) => Array.from({ length: width }, (_, c) => r[c] ?? ''));
  const parsed = even.map((r) => r.map(inline));
  const numeric = head.map((_, c) => {
    let some = false;
    for (const row of parsed) {
      const t = plain(row[c]!).trim();
      if (NOTHING.test(t)) continue;
      if (t.length > 32 || !NUMBER.test(t)) return false;
      some = true;
    }
    return some;
  });
  return {
    type: 'table',
    align: head.map((_, c) => align[c] ?? (numeric[c] ? 'right' : undefined)),
    numeric,
    head: head.map(inline),
    rows: parsed,
  };
}

/** A table as tab-separated text, which a spreadsheet takes in. */
export const tsv = (t: Extract<Block, { type: 'table' }>): string =>
  [t.head, ...t.rows]
    .map((row) => row.map((cell) => plain(cell).replace(/[\t\n]/g, ' ')).join('\t'))
    .join('\n');

const FENCE = /^([ \t]*)(`{3,}(?=[^`]*$)|~{3,})[ \t]*([^\s`{]*)/;
const ITEM = /^([ \t]*)([-*+]|\d{1,9}[.)])(?:([ \t]+)(.*))?$/;
const HEADING = /^ {0,3}(#{1,6})(?=[ \t]|$)(.*)$/;
const RULE = /^ {0,3}([-*_])(?:[ \t]*\1){2,}[ \t]*$/;
const QUOTE = /^ {0,3}> ?/;
const TASK = /^\[([ xX])\](?:\s+|$)/;
const HALF = /^[ \t]*(?:`{1,2}|~{1,2}|[-*+]|\d{1,9}[.)])[ \t]*$/;

function indent(line: string): number {
  let n = 0;
  while (line[n] === ' ' || line[n] === '\t') n++;
  return n;
}

function title(rest: string): string {
  const t = rest.trim();
  let end = t.length;
  while (t[end - 1] === '#') end--;
  return end === 0 || t[end - 1] === ' ' || t[end - 1] === '\t' ? t.slice(0, end).trimEnd() : t;
}

/** Whether a line ends a paragraph by starting something else. */
function starts(lines: string[], i: number, writing: boolean, nest: boolean): boolean {
  const line = lines[i]!;
  if (FENCE.test(line) || HEADING.test(line) || RULE.test(line)) return true;
  if (nest) {
    if (QUOTE.test(line)) return true;
    const item = ITEM.exec(line);
    // A number at a line's start is mostly a year or a count, unless a list could begin with it.
    if (item?.[4] && (!/\d/.test(item[2]!) || Number.parseInt(item[2]!, 10) === 1)) return true;
  }
  return !!tableAt(lines, i, writing);
}

function blocks(lines: string[], writing: boolean, depth: number): Block[] {
  const out: Block[] = [];
  const nest = depth < DEEPEST;
  let para: string[] = [];
  const flush = () => {
    if (para.length) out.push({ type: 'paragraph', inline: inline(para.join('\n')) });
    para = [];
  };
  let i = 0;
  while (i < lines.length) {
    const line = lines[i]!;
    const last = i === lines.length - 1;
    // Half a mark at the end of a text being written waits for its other half.
    if (writing && last && (HALF.test(line) || (line.trimStart().startsWith('|') && !para.length)))
      break;
    if (writing && i === lines.length - 2 && !para.length && line.trimStart().startsWith('|')) {
      const under = lines[i + 1]!.trim();
      if (under.startsWith('|') && HALF_DIVIDER.test(under) && !under.includes('-')) break;
    }
    const fence = FENCE.exec(line);
    const heading = HEADING.exec(line);
    const item = nest ? ITEM.exec(line) : null;
    const table = tableAt(lines, i, writing);
    if (!line.trim()) {
      flush();
      i++;
    } else if (fence) {
      flush();
      const [, pad, mark] = fence;
      const code: string[] = [];
      for (i++; i < lines.length; i++) {
        const t = lines[i]!.trim();
        const closes = t[0] === mark![0] && [...t].every((c) => c === mark![0]);
        if (closes && t.length >= mark!.length) break;
        if (writing && closes && i === lines.length - 1) continue;
        code.push(lines[i]!.slice(Math.min(pad!.length, indent(lines[i]!))));
      }
      i++;
      out.push({ type: 'code', text: code.join('\n'), lang: fence[3]! });
    } else if (heading) {
      flush();
      out.push({ type: 'heading', level: heading[1]!.length, inline: inline(title(heading[2]!)) });
      i++;
    } else if (RULE.test(line)) {
      flush();
      out.push({ type: 'rule' });
      i++;
    } else if (nest && QUOTE.test(line)) {
      flush();
      const inner: string[] = [];
      while (i < lines.length && QUOTE.test(lines[i]!)) inner.push(lines[i++]!.replace(QUOTE, ''));
      out.push({ type: 'quote', blocks: blocks(inner, writing && i === lines.length, depth + 1) });
    } else if (table) {
      flush();
      const rows: string[][] = [];
      for (i += 2; i < lines.length && lines[i]!.includes('|') && !FENCE.test(lines[i]!); i++)
        rows.push(split(lines[i]!));
      out.push(makeTable(table.head, table.align, rows));
    } else if (item && (!para.length || starts(lines, i, writing, nest))) {
      flush();
      i = list(lines, i, writing, depth, out);
    } else {
      // Two spaces or a backslash break a line; every line break is shown anyway.
      para.push(line.trimStart());
      i++;
    }
  }
  flush();
  return out;
}

/** Reads the list starting at `i` into `out`, and says where it ends. */
function list(lines: string[], i: number, writing: boolean, depth: number, out: Block[]): number {
  const first = ITEM.exec(lines[i]!)!;
  const margin = first[1]!.length;
  const ordered = /\d/.test(first[2]!);
  const made: Block = {
    type: 'list',
    ordered,
    start: ordered ? Number.parseInt(first[2]!, 10) : 1,
    items: [],
  };
  out.push(made);
  while (i < lines.length) {
    const item = ITEM.exec(lines[i]!);
    if (
      !item ||
      item[1]!.length >= margin + 2 ||
      /\d/.test(item[2]!) !== ordered ||
      RULE.test(lines[i]!)
    )
      break;
    if (writing && i === lines.length - 1 && HALF.test(lines[i]!)) return lines.length;
    const column = item[1]!.length + item[2]!.length + Math.min(item[3]?.length ?? 1, 4);
    let head = item[4] ?? '';
    const task = TASK.exec(head);
    if (task) head = head.slice(task[0].length);
    const inner = [head];
    i++;
    while (i < lines.length) {
      let next = i;
      while (next < lines.length && !lines[next]!.trim()) next++;
      const line = lines[next];
      if (line === undefined || indent(line) < margin + 2) {
        // Blank lines before the next item are its list's, not this item's.
        if (line !== undefined && ITEM.test(line)) i = next;
        break;
      }
      for (; i < next; i++) inner.push('');
      inner.push(line.slice(Math.min(column, indent(line))));
      i++;
    }
    made.items.push({
      ...(task && { task: task[1] !== ' ' }),
      blocks: blocks(inner, writing && i === lines.length, depth + 1),
    });
  }
  return i;
}

/** `writing` says the text is still coming in. */
export function parse(source: string, writing = false): Block[] {
  const lines = source.replace(/\r\n?/g, '\n').split('\n');
  while (lines.length && !lines.at(-1)!.trim()) lines.pop();
  return blocks(lines, writing, 0);
}
