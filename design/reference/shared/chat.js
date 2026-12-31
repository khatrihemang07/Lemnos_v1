// PROTOTYPE. Invented data and a pretend AI, the same for all designs. Global: Chat
// const c = Chat(onChange); c.state = { chats, openId, live, mode }; c.open(id); c.fresh(); c.send(text); c.stop(); c.set(mode)
// chat: { id, title, icon, when, ai, status:'idle'|'working'|'failed'|'unread', messages }
// message: { from:'you', text } | { from:'ai', state:'working'|'done'|'stopped'|'failed', steps:[{kind,label,secs}], now:{kind,label,secs}|null,
//            secs, text (light markdown: **bold**, `code`, "- " lists, ``` blocks), files:[{name,plus,minus}], cost, reason }
// kinds: think read edit run web. onChange(type): 'tick' (only the live message moved) or 'all'.
window.Chat = (onChange) => {
  const code = '```\nexport function total(lines, rate) {\n  const sum = lines.reduce((s, l) => s + l.price, 0);\n  return round(sum * (1 + rate));\n}\n```';
  const S = (kind, label, secs) => ({ kind, label, secs });
  const start = () => [
    { id: 'invoice', title: 'Invoice totals are off', icon: 'receipt', when: 'Now', ai: 'Claude', status: 'idle', messages: [
      { from: 'you', text: 'Morning! Are you connected to my Mac?' },
      { from: 'ai', state: 'done', steps: [], secs: 2, text: 'Yes, and everything is ready. What are we doing today?', files: [], cost: 0.01 },
      { from: 'you', text: 'Some invoices are one cent too high since yesterday. The code is in ~/Code/ledger. Find out why and fix it.' },
      { from: 'ai', state: 'done', secs: 134, cost: 0.42, steps: [S('read', 'Read totals.ts', 1), S('run', 'Ran the tests, 2 failed', 9), S('think', 'Thought about it', 21), S('edit', 'Edited totals.ts', 2), S('edit', 'Edited totals.test.ts', 3), S('run', 'Ran the tests, all 48 passed', 9)],
        text: 'Fixed. Tax was rounded on **every line** and then again on the **total**, so some invoices ended up a cent too high.\n\nIt is now rounded once, at the end:\n\n' + code + '\n\nTwo invoices went out with the wrong total:\n\n- `1042`, sent yesterday at 18:20\n- `1047`, sent yesterday at 21:05\n\nAll 48 tests pass. I have not committed anything.', files: [{ name: 'totals.ts', plus: 3, minus: 5 }, { name: 'totals.test.ts', plus: 12, minus: 0 }] },
      { from: 'you', text: 'Nice, thank you.' },
      { from: 'ai', state: 'done', steps: [], secs: 2, text: 'Any time. Shall I write a short note to those two customers?', files: [], cost: 0.01 },
    ] },
    { id: 'photos', title: 'Rename the Lisbon photos', icon: 'photo', when: '21:42', ai: 'Claude', status: 'unread', messages: [
      { from: 'you', text: 'Rename the photos in Pictures/Lisbon by the day and time they were taken.' },
      { from: 'ai', state: 'done', secs: 94, cost: 0.31, steps: [S('read', 'Looked through 214 photos', 12), S('run', 'Made a backup', 20), S('run', 'Renamed 214 photos', 31)], text: 'All 214 photos are renamed, for example `2026-10-04 18.22.jpg`.\n\nThe originals are safe in **Pictures/Lisbon originals**. Three photos had no date inside, so I used the date of the file.', files: [] },
    ] },
    { id: 'books', title: 'A page for my reading list', icon: 'book', when: 'Yesterday', ai: 'Codex', status: 'failed', messages: [
      { from: 'you', text: 'Make a simple web page from books.csv, newest first.' },
      { from: 'ai', state: 'failed', secs: 41, cost: null, steps: [S('read', 'Read books.csv', 1), S('edit', 'Wrote index.html', 4)], text: 'I read the list and started on the page.', files: [{ name: 'index.html', plus: 64, minus: 0 }], reason: 'Codex reached its usage limit. It resets at 23:00. What was done so far is kept.' },
    ] },
    { id: 'disk', title: 'Why is the disk full?', icon: 'disk', when: 'Monday', ai: 'Command Code', status: 'idle', messages: [
      { from: 'you', text: 'What is using the most space on this Mac? Do not delete anything.' },
      { from: 'ai', state: 'done', secs: 77, cost: 0.03, steps: [S('run', 'Measured the largest folders', 38), S('read', 'Looked inside Developer', 6)], text: 'Mostly old build files:\n\n- **38 GB** old build files, in 11 projects\n- **14 GB** phone simulators\n- **11 GB** photos\n\nNothing was deleted. The build files can all be made again.', files: [] },
    ] },
    { id: 'notes', title: 'Notes from the talk', icon: 'note', when: 'Sunday', ai: 'Claude', status: 'idle', messages: [
      { from: 'you', text: 'Turn talk.txt into one page of notes.' },
      { from: 'ai', state: 'done', secs: 58, cost: 0.19, steps: [S('read', 'Read talk.txt', 1), S('edit', 'Wrote notes.md', 5)], text: 'Done, in `notes.md`. It has six points, each with the example the speaker used.', files: [{ name: 'notes.md', plus: 31, minus: 0 }] },
    ] },
  ];
  const script = [S('think', 'Thinking', 3), S('read', 'Reading invoices.csv', 2), S('read', 'Reading the last email', 2), S('think', 'Thinking', 3), S('edit', 'Writing note-1042.md', 3), S('edit', 'Writing note-1047.md', 3), S('run', 'Checking the amounts', 4)];
  const past = { 'Reading invoices.csv': 'Read invoices.csv', 'Reading the last email': 'Read the last email', 'Writing note-1042.md': 'Wrote note-1042.md', 'Writing note-1047.md': 'Wrote note-1047.md', 'Checking the amounts': 'Checked the amounts', Thinking: 'Thought about it' };
  const reply = 'Both notes are ready to read:\n\n- `note-1042.md`\n- `note-1047.md`\n\nEach says the total was **one cent** too high, says sorry, and gives the right amount. I have not sent them.';
  const st = { chats: start(), openId: 'invoice', live: null, mode: 'done' };
  let timer = 0, n = 0;
  const chat = () => st.chats.find((c) => c.id === st.openId) || null;
  const end = (state, more = {}) => { clearInterval(timer); const { chat: c, msg } = st.live; Object.assign(msg, { state, now: null }, more); c.status = state === 'failed' ? 'failed' : c.id === st.openId ? 'idle' : 'unread'; st.live = null; onChange('all'); };
  const run = (c, from = 0) => {
    const msg = { from: 'ai', state: 'working', steps: [], now: null, secs: 0, text: '', files: [], cost: null };
    script.slice(0, from).forEach((s) => { msg.steps.push({ ...s, label: past[s.label] }); msg.secs += s.secs; });
    c.messages.push(msg); c.status = 'working'; st.live = { chat: c, msg };
    let i = from, t = 0, w = 0; const parts = reply.split(/(?<=\s)/);
    msg.now = { ...script[i], secs: 0 };
    timer = setInterval(() => { // every 100 ms
      t += 1; if (t % 10 === 0) { msg.secs += 1; if (msg.now) msg.now.secs += 1; }
      if (i < script.length) { if (msg.now.secs >= script[i].secs) { msg.steps.push({ ...script[i], label: past[script[i].label] }); i += 1; msg.now = i < script.length ? { ...script[i], secs: 0 } : { kind: 'edit', label: 'Writing the answer', secs: 0 }; } }
      else { w += 1; msg.text = parts.slice(0, w).join(''); if (w >= parts.length) return end('done', { cost: 0.12, files: [{ name: 'note-1042.md', plus: 9, minus: 0 }, { name: 'note-1047.md', plus: 9, minus: 0 }] }); }
      onChange('tick');
    }, 100);
  };
  const api = {
    state: st, chat,
    open(id) { st.openId = id; const c = chat(); if (c?.status === 'unread') c.status = 'idle'; onChange('all'); },
    fresh() { st.openId = null; onChange('all'); },
    send(text) { text = text.trim(); if (!text || st.live || st.mode === 'away') return false; let c = chat(); if (!c) { c = { id: 'n' + ++n, title: text.length > 34 ? text.slice(0, 33).trim() + '…' : text, icon: 'chat', when: 'Now', ai: 'Claude', status: 'idle', messages: [] }; st.chats.unshift(c); st.openId = c.id; } c.when = 'Now'; c.messages.push({ from: 'you', text }); run(c); onChange('all'); return true; },
    stop() { if (st.live) end('stopped', { reason: 'You stopped this. What was done so far is kept.' }); },
    // done | working | new (no chat open) | away (the Mac cannot be reached: read only)
    set(mode) { clearInterval(timer); Object.assign(st, { chats: start(), openId: mode === 'new' ? null : 'invoice', live: null, mode }); if (mode === 'working') { const c = chat(); c.messages.push({ from: 'you', text: 'Yes please, one for each. Keep them short and kind.' }); run(c, 3); } onChange('all'); },
  };
  return api;
};
Chat.esc = (v) => String(v).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
Chat.time = (s) => (s < 60 ? `${s} s` : `${Math.floor(s / 60)} min${s % 60 ? ` ${s % 60} s` : ''}`);
// Safe HTML from the light markdown: <p>, <ul><li>, <pre><code>, <strong>, <code>
Chat.html = (text) => { const inl = (s) => Chat.esc(s).replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>').replace(/`([^`]+)`/g, '<code>$1</code>'); return text.split(/(```[\s\S]*?(?:```|$))/).map((b) => (b.startsWith('```') ? `<pre><code>${Chat.esc(b.replace(/^```\n?|\n?```$/g, ''))}</code></pre>` : b.trim().split(/\n\n+/).filter(Boolean).map((p) => (/^- /.test(p) ? `<ul>${p.split('\n').map((l) => `<li>${inl(l.replace(/^- /, ''))}</li>`).join('')}</ul>` : `<p>${inl(p)}</p>`)).join(''))).join(''); };
// A reply is short (drawn as a bubble) when it is finished, brief and plain.
Chat.isShort = (m) => m.state === 'done' && !m.steps.length && m.text.length < 160 && !/\n|```/.test(m.text);
// The page around the design sends { mode, theme }; also read from the address.
Chat.frame = (apply) => { const q = new URLSearchParams(location.search), v = { mode: q.get('mode') || 'done', theme: q.get('theme') || 'light' }; const go = (x) => { document.documentElement.dataset.theme = x.theme; apply(x); }; addEventListener('message', (e) => { if (e.data?.proto) { const old = v.mode; Object.assign(v, e.data.proto); go({ ...v, same: old === v.mode && !e.data.proto.again }); } }); go(v); };
