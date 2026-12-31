// PROTOTYPE. Builds on chat.js (load it first): several AIs at work at once, commands, and data for every module. Global: Fleet
// const f = Fleet(onChange)   onChange('tick' | 'all')
// f.state = { place:'home'|'chat'|'activity'|'analysis'|'settings', openId, chats, ais, mode, drafts:{[chatId|'home']:text} }
//   chats and messages have the shapes described in chat.js; a working chat has status 'working' and its last message is live.
// f.go(place) f.open(id) f.fresh() f.chat() f.live(chat) -> its live message or null
// f.send(text, chatId|null) -> chat id or null. Understands a leading "@codex" etc. null starts a new chat. A working chat refuses.
// f.stop(id) f.stopAll() f.setDefault(aiId) f.groups() -> { needs, working, rest } f.next(+1|-1) -> opens the next chat in list order
// f.set(mode): home (three at work) | chat (one open, two at work) | quiet (nothing running) | away (read only)
// Fleet.commands(f) -> [{ id, title, hint, group:'Go to'|'Chats'|'Do', key, words, run(), off }] for a command bar; Fleet.find(list, query) filters and ranks.
// Fleet.keys(f, extra) -> installs the keyboard, see below. Fleet.suggest(text) -> { kind:'ai'|'action', options:[{ insert, title, hint }] } | null while typing @ or /
window.Fleet = (onChange) => {
  const S = (kind, label, past, secs) => ({ kind, label, past, secs });
  const AIS = [{ id: 'claude', name: 'Claude', line: 'Signed in, Opus 5.6' }, { id: 'codex', name: 'Codex', line: 'Signed in' }, { id: 'command', name: 'Command Code', line: 'Signed in, DeepSeek V4' }];
  const SCRIPTS = {
    notes: { steps: [S('think', 'Thinking', 'Thought about it', 3), S('read', 'Reading invoices.csv', 'Read invoices.csv', 3), S('edit', 'Writing note-1042.md', 'Wrote note-1042.md', 5), S('edit', 'Writing note-1047.md', 'Wrote note-1047.md', 5), S('run', 'Checking the amounts', 'Checked the amounts', 4)], text: 'Both notes are ready to read:\n\n- `note-1042.md`\n- `note-1047.md`\n\nEach says the total was **one cent** too high, says sorry, and gives the right amount. I have not sent them.', files: [{ name: 'note-1042.md', plus: 9, minus: 0 }, { name: 'note-1047.md', plus: 9, minus: 0 }] },
    page: { steps: [S('read', 'Reading books.csv', 'Read books.csv', 3), S('edit', 'Writing index.html', 'Wrote index.html', 8), S('edit', 'Writing style.css', 'Wrote style.css', 7), S('run', 'Opening the page to check it', 'Opened the page', 5), S('edit', 'Fixing the dates', 'Fixed the dates', 4)], text: 'The page is ready in `Lemnos/reading-list`. It lists **61 books**, newest first, and works offline.', files: [{ name: 'index.html', plus: 84, minus: 0 }, { name: 'style.css', plus: 52, minus: 0 }] },
    disk: { steps: [S('run', 'Measuring the largest folders', 'Measured the largest folders', 14), S('read', 'Looking inside Developer', 'Looked inside Developer', 6), S('think', 'Thinking', 'Thought about it', 4)], text: 'Mostly old build files:\n\n- **38 GB** old build files, in 11 projects\n- **14 GB** phone simulators\n- **11 GB** photos\n\nNothing was deleted. The build files can all be made again.', files: [] },
    any: { steps: [S('think', 'Thinking', 'Thought about it', 2), S('read', 'Looking through the folder', 'Looked through the folder', 3), S('edit', 'Making the change', 'Made the change', 5), S('run', 'Checking the result', 'Checked the result', 4)], text: 'Done. I made the change and checked it. Nothing else was touched.', files: [{ name: 'main.ts', plus: 14, minus: 3 }] },
  };
  const base = () => { const c = window.Chat(() => {}).state.chats; const by = (id) => c.find((x) => x.id === id);
    by('books').id = 'recipes'; by('recipes').title = 'Sort the recipe folder'; by('recipes').messages = [{ from: 'you', text: 'Sort my recipes into folders by meal.' }, { from: 'ai', state: 'failed', secs: 41, cost: null, steps: [{ kind: 'read', label: 'Read 86 recipes', secs: 9 }, { kind: 'run', label: 'Moved 31 recipes', secs: 6 }], text: 'I sorted 31 of 86 recipes.', files: [], reason: 'Codex reached its usage limit. It resets at 23:00. What was done so far is kept.' }];
    by('disk').messages = [by('disk').messages[0]]; by('disk').when = 'Now';
    const page = { id: 'page', title: 'A page for my reading list', icon: 'book', when: 'Now', ai: 'Codex', status: 'idle', messages: [{ from: 'you', text: 'Make a simple web page from books.csv, newest first.' }] };
    return [by('invoice'), page, by('disk'), by('photos'), by('recipes'), by('notes')]; };
  const st = { place: 'home', openId: 'invoice', chats: base(), ais: AIS.map((a, i) => ({ ...a, isDefault: !i })), mode: 'home', drafts: {} };
  const jobs = new Map(); let n = 0, clock = 0;
  const get = (id) => st.chats.find((c) => c.id === id) || null;
  const f = {
    state: st, chat: () => get(st.openId), live: (c) => (jobs.has(c?.id) ? jobs.get(c.id).msg : null),
    go(place) { st.place = place; if (place === 'chat') seen(); onChange('all'); },
    open(id) { if (!get(id)) return; st.openId = id; st.place = 'chat'; seen(); onChange('all'); },
    fresh() { st.openId = null; st.place = 'chat'; onChange('all'); },
    groups() { const w = st.chats.filter((c) => c.status === 'working'), needs = st.chats.filter((c) => c.status === 'failed' || c.status === 'unread'); return { needs, working: w, rest: st.chats.filter((c) => !w.includes(c) && !needs.includes(c)) }; },
    next(d) { const g = f.groups(), l = [...g.needs, ...g.working, ...g.rest]; if (l.length) f.open(l[(Math.max(0, l.findIndex((c) => c.id === st.openId)) + d + l.length) % l.length].id); },
    send(text, id) {
      let ai = null; text = text.trim().replace(/^@(claude|codex|command)\b\s*/i, (_, a) => { ai = AIS.find((x) => x.id === a.toLowerCase()).name; return ''; });
      let c = id ? get(id) : null; if (!text || st.mode === 'away' || (c && jobs.has(c.id))) return null;
      if (!c) { c = { id: 'n' + ++n, title: text.length > 34 ? text.slice(0, 33).trim() + '…' : text, icon: 'chat', when: 'Now', ai: ai || st.ais.find((a) => a.isDefault).name, status: 'idle', messages: [] }; st.chats.unshift(c); } else if (ai) c.ai = ai;
      c.when = 'Now'; c.messages.push({ from: 'you', text }); start(c, c.id === 'invoice' ? 'notes' : 'any'); onChange('all'); return c.id;
    },
    stop(id) { if (jobs.has(id)) end(id, 'stopped', { reason: 'You stopped this. What was done so far is kept.' }); },
    stopAll() { [...jobs.keys()].forEach((id) => f.stop(id)); },
    setDefault(id) { st.ais.forEach((a) => (a.isDefault = a.id === id)); onChange('all'); },
    set(mode) {
      jobs.clear(); Object.assign(st, { mode, chats: base(), openId: 'invoice', place: mode === 'chat' ? 'chat' : 'home', drafts: {} });
      if (mode === 'quiet' || mode === 'away') ['page', 'disk'].forEach((id) => { const c = get(id), s = SCRIPTS[id]; c.when = 'Today'; c.messages.push({ from: 'ai', state: 'done', steps: s.steps.map((x) => ({ kind: x.kind, label: x.past, secs: x.secs })), secs: s.steps.reduce((a, x) => a + x.secs, 0), text: s.text, files: s.files, cost: 0.14 }); });
      else { start(get('page'), 'page', 1); start(get('disk'), 'disk'); if (mode === 'home') { get('invoice').messages.push({ from: 'you', text: 'Yes please, one for each. Keep them short and kind.' }); start(get('invoice'), 'notes', 1); } }
      onChange('all');
    },
  };
  const seen = () => { const c = get(st.openId); if (c?.status === 'unread') c.status = 'idle'; };
  const start = (c, name, from = 0) => { const s = SCRIPTS[name], msg = { from: 'ai', state: 'working', steps: [], now: null, secs: 0, text: '', files: [], cost: null }; s.steps.slice(0, from).forEach((x) => { msg.steps.push({ kind: x.kind, label: x.past, secs: x.secs }); msg.secs += x.secs; }); msg.now = { kind: s.steps[from].kind, label: s.steps[from].label, secs: 0 }; c.messages.push(msg); c.status = 'working'; jobs.set(c.id, { c, msg, s, i: from, t: 0, w: 0, parts: s.text.split(/(?<=\s)/) }); };
  const end = (id, state, more) => { const { c, msg } = jobs.get(id); jobs.delete(id); Object.assign(msg, { state, now: null }, more); c.status = st.place === 'chat' && st.openId === id ? 'idle' : state === 'done' ? 'unread' : 'idle'; onChange('all'); };
  clock = setInterval(() => { if (!jobs.size) return; let all = false; for (const [id, j] of [...jobs]) { j.t += 1; if (j.t % 10 === 0) { j.msg.secs += 1; j.msg.now.secs += 1; }
    if (j.i < j.s.steps.length) { const x = j.s.steps[j.i]; if (j.msg.now.secs >= x.secs) { j.msg.steps.push({ kind: x.kind, label: x.past, secs: x.secs }); j.i += 1; const y = j.s.steps[j.i]; j.msg.now = y ? { kind: y.kind, label: y.label, secs: 0 } : { kind: 'edit', label: 'Writing the answer', secs: 0 }; } }
    else { j.msg.text = j.parts.slice(0, ++j.w).join(''); if (j.w >= j.parts.length) { end(id, 'done', { files: j.s.files, cost: 0.12 }); all = true; } } } if (!all) onChange('tick'); }, 100);
  return f;
};
Fleet.PLACES = [['home', 'Home', 'h'], ['chat', 'Chat', 'c'], ['activity', 'Activity', 'a'], ['analysis', 'Analysis', 'n'], ['settings', 'Settings', 's']];
Fleet.commands = (f) => { const st = f.state, c = f.chat(), icon = document.documentElement; return [
  ...Fleet.PLACES.map(([id, title, key]) => ({ id: 'go-' + id, group: 'Go to', title, hint: '', key, words: 'go open ' + title, run: () => f.go(id) })),
  { id: 'new', group: 'Do', title: 'New chat', hint: '', key: 't', words: 'new task start ask', run: () => f.fresh() },
  { id: 'stop', group: 'Do', title: 'Stop this task', hint: c?.title || '', key: '.', words: 'stop cancel halt', off: !(st.place === 'chat' && f.live(c)), run: () => f.stop(c.id) },
  { id: 'stopall', group: 'Do', title: 'Stop everything', hint: '', key: '', words: 'stop all cancel', off: !f.groups().working.length, run: () => f.stopAll() },
  { id: 'next', group: 'Do', title: 'Next chat', hint: '', key: 'j', words: 'next down', run: () => f.next(1) }, { id: 'prev', group: 'Do', title: 'Previous chat', hint: '', key: 'k', words: 'previous up back', run: () => f.next(-1) },
  { id: 'theme', group: 'Do', title: icon.dataset.theme === 'dark' ? 'Light theme' : 'Dark theme', hint: '', key: 'd', words: 'theme dark light appearance night', run: () => { icon.dataset.theme = icon.dataset.theme === 'dark' ? 'light' : 'dark'; } },
  ...st.chats.map((x, i) => ({ id: 'chat-' + x.id, group: 'Chats', title: x.title, hint: x.status === 'working' ? f.live(x).now.label : { failed: 'Needs you', unread: 'New reply' }[x.status] || x.ai, key: i < 9 ? String(i + 1) : '', words: 'chat ' + x.ai, run: () => f.open(x.id) })),
].filter((x) => !x.off); };
Fleet.find = (list, q) => { q = q.trim().toLowerCase(); if (!q) return list; const score = (x) => { const t = x.title.toLowerCase(); return t.startsWith(q) ? 0 : t.split(/\s+/).some((w) => w.startsWith(q)) ? 1 : t.includes(q) ? 2 : (x.words + ' ' + x.hint).toLowerCase().includes(q) ? 3 : 9; }; return list.map((x) => [score(x), x]).filter(([s]) => s < 9).sort((a, b) => a[0] - b[0]).map(([, x]) => x); };
// Keyboard. extra = { palette(), help(), focusBox(), escape(), hints(on), run?(command) }
// Cmd or Ctrl+K: palette. Option held: hints(true), and Option + a command's key runs it from anywhere, also while typing.
// Outside a text box the same keys work alone; "/" or "i" focuses the message box; "?" opens help. Escape: escape().
Fleet.keys = (f, x) => { const typing = () => /^(TEXTAREA|INPUT|SELECT)$/.test(document.activeElement?.tagName || ''); let held = 0; const off = () => { clearTimeout(held); held = 0; x.hints(false); };
  addEventListener('keydown', (e) => { if (e.isComposing) return; if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); return x.palette(); } if (e.key === 'Escape') return x.escape(e); if (e.key === 'Alt') { if (!held) held = setTimeout(() => x.hints(true), 160); return; } if (e.metaKey || e.ctrlKey) return;
    if (document.querySelector('[role=dialog]:not([hidden])') || (!e.altKey && typing())) return; const k = e.code.startsWith('Key') ? e.code.slice(3).toLowerCase() : e.code.startsWith('Digit') ? e.code.slice(5) : e.key; if (!e.altKey && e.key === '?') { e.preventDefault(); return x.help(); } if (!e.altKey && (k === '/' || k === 'i')) { e.preventDefault(); return x.focusBox(); }
    const c = Fleet.commands(f).find((y) => y.key && (y.key === k || (y.key === '.' && e.code === 'Period'))); if (c) { e.preventDefault(); (x.run || ((y) => y.run()))(c); } });
  addEventListener('keyup', (e) => { if (e.key === 'Alt') off(); }); addEventListener('blur', off); };
Fleet.suggest = (text) => { const m = text.match(/^([@/])(\w*)$/); if (!m) return null; const all = m[1] === '@' ? [['@claude ', 'Claude', 'Best for code'], ['@codex ', 'Codex', 'Fast'], ['@command ', 'Command Code', 'Low cost']] : [['/new', 'New chat', ''], ['/stop', 'Stop this task', ''], ['/home', 'Home', ''], ['/activity', 'Activity', ''], ['/analysis', 'Analysis', ''], ['/settings', 'Settings', '']]; const o = all.filter(([i, t]) => (i.slice(1) + ' ' + t).toLowerCase().includes(m[2].toLowerCase())).map(([insert, title, hint]) => ({ insert, title, hint })); return o.length ? { kind: m[1] === '@' ? 'ai' : 'action', options: o } : null; };
// Runs "/new", "/stop" and so on. Returns true when it was a command.
Fleet.slash = (f, text) => { const c = { '/new': () => f.fresh(), '/stop': () => (f.state.place === 'chat' && f.live(f.chat()) ? f.stop(f.state.openId) : f.stopAll()), '/home': () => f.go('home'), '/activity': () => f.go('activity'), '/analysis': () => f.go('analysis'), '/settings': () => f.go('settings') }[text.trim().toLowerCase()]; if (c) c(); return !!c; };
// Other modules. level 'event' shows only under "Everything".
Fleet.activity = [['21:50', 'Today', 'Task given', 'A page for my reading list', 'Pixel'], ['21:49', 'Today', 'Phone connected', 'Pixel, home Wi-Fi', 'Pixel', 'event'], ['21:43', 'Today', 'Task done', 'Rename the Lisbon photos', 'MacBook'], ['21:43', 'Today', 'Command run', 'Renamed 214 photos', 'MacBook', 'event'], ['19:20', 'Today', 'Default AI changed', 'Codex to Claude', 'MacBook'], ['18:09', 'Today', 'Task done', 'Invoice totals are off', 'MacBook'], ['18:08', 'Today', 'File changed', 'totals.ts, +3 -5', 'MacBook', 'event'], ['22:18', 'Yesterday', 'Task failed', 'Sort the recipe folder. Codex reached its limit', 'Pixel'], ['16:40', 'Yesterday', 'Device paired', 'iPad, in the browser', 'MacBook'], ['09:02', 'Yesterday', 'Lemnos started', 'Version 0.1.0', 'MacBook', 'event']].map(([time, day, what, detail, device, level = 'change']) => ({ time, day, what, detail, device, level, bad: what === 'Task failed' }));
Fleet.analysis = { days: [['Thu', 0.55], ['Fri', 1.08], ['Sat', 0], ['Sun', 0.51], ['Mon', 1.82], ['Tue', 0.27], ['Wed', 0.82]], cost: 5.05, tasks: 23, done: 21, failed: 1, stopped: 1, minutes: 38, ais: [['Claude', 4.0, 12], ['Codex', 0.86, 8], ['Command Code', 0.19, 3]], limits: [['Claude, 5 hours', 12], ['Claude, 7 days', 26], ['Codex, 30 days', 100]] };
Fleet.devices = [['MacBook', 'Does the work', 'here'], ['Pixel', 'Connected, home Wi-Fi', 'on'], ['iPad', 'Last seen on Sunday', 'off']];
