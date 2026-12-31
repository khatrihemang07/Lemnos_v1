// PROTOTYPE. Activity: what happened, did it work, what changed on this Mac, where was trouble.
(() => {
  const ic = (d) => `<svg class="ac-ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${d}"/></svg>`;
  const I = {
    search: 'M11 4a7 7 0 100 14 7 7 0 000-14zM16 16l4 4', back: 'M19 12H5M11 6l-6 6 6 6', chev: 'M9 6l6 6-6 6', close: 'M6 6l12 12M18 6L6 18',
    good: 'M5 12l5 5 9-10', warn: 'M12 4l9 16H3zM12 10v4M12 17h.01', bad: 'M12 3a9 9 0 100 18 9 9 0 000-18zM9 9l6 6M15 9l-6 6',
    think: 'M12 3a9 9 0 100 18 9 9 0 000-18zM12 7v5l3 2', read: 'M5 4h9l5 5v11H5zM14 4v5h5M9 13h6M9 16h6', change: 'M4 20l4-1L19 8l-3-3L5 16zM14 7l3 3',
    run: 'M4 6l6 6-6 6M12 18h8', web: 'M12 3a9 9 0 100 18 9 9 0 000-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18', helper: 'M9 5a3 3 0 100 6 3 3 0 000-6zM3 20c0-4 3-6 6-6s6 2 6 6M17 8v6M14 11h6',
    plan: 'M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01', app: 'M4 5h16v14H4zM4 9h16', said: 'M4 5h16v11H10l-5 4v-4H4z', tokens: 'M5 19V9M12 19V5M19 19v-7',
  };
  const KIND = { think: 'Thinking', read: 'Read', change: 'Change', run: 'Command', web: 'Web', helper: 'Helper', plan: 'Plan', app: 'App', said: 'Said', tokens: 'Tokens' };
  const LEVEL = { good: 'Good', warn: 'Careful', bad: 'Problem' };
  const FILTERS = [['all', 'All'], ['files', 'Files changed'], ['cmd', 'Commands'], ['web', 'Web'], ['trouble', 'Trouble'], ['app', 'App and devices']];
  const num = (n) => Number(n || 0).toLocaleString('en-GB');
  const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;

  const css = `
.ac-root{display:flex;flex-direction:column;height:100%;min-height:0;color:var(--l2);font-size:15px;line-height:1.45}
.ac-root *{box-sizing:border-box}
.ac-root [hidden]{display:none!important}
.ac-root button{font:inherit;color:inherit;background:none;border:0;cursor:pointer;touch-action:manipulation;-webkit-tap-highlight-color:transparent;user-select:none}
.ac-root button:focus-visible,.ac-root input:focus-visible{outline:2px solid var(--lamp);outline-offset:-2px}
.ac-ic{width:20px;height:20px;flex:none}
.ac-root mark{background:var(--lamp-soft);color:var(--l1);border-radius:2px;box-shadow:0 0 0 1px var(--lamp)}
.ac-top{display:flex;align-items:center;gap:16px;padding:20px 24px 12px}
.ac-top h1{margin:0;font-size:28px;color:var(--l1);flex:1}
.ac-search{display:flex;align-items:center;gap:8px;background:var(--plane);border-radius:8px;padding:0 12px;width:340px;color:var(--l3)}
.ac-search input{flex:1;min-width:0;background:none;border:0;color:var(--l1);font:inherit;height:36px}
.ac-chips{display:flex;flex-wrap:wrap;gap:8px;padding:0 24px 16px}
.ac-root .ac-chip{height:32px;padding:0 12px;border-radius:16px;white-space:nowrap;font-size:14px}
.ac-root .ac-chip[aria-pressed=true]{background:var(--lit);color:var(--l1);font-weight:600;box-shadow:inset 0 0 0 1px var(--lamp)}
.ac-chip span{color:var(--l3);margin-left:6px}
.ac-body{flex:1;min-height:0}
.ac-mac .ac-body{display:grid;grid-template-columns:300px minmax(0,1fr)}
.ac-mac .ac-list,.ac-mac .ac-detail{overflow:auto;overscroll-behavior:contain;min-height:0}
.ac-list{padding:0 12px 32px}
.ac-detail{padding:0 24px 48px 16px}
.ac-day{margin:8px 12px;font-size:13px;font-weight:600;color:var(--l3)}
.ac-root .ac-item{display:block;width:100%;text-align:left;padding:12px;border-radius:8px;position:relative;min-height:72px}
.ac-root .ac-item[aria-current=true]{background:var(--lit)}
.ac-item[aria-current=true]::before{content:'';position:absolute;left:0;top:14px;bottom:14px;width:3px;border-radius:2px;background:var(--lamp)}
.ac-item b{display:block;color:var(--l1);font-weight:600}
.ac-item small{display:block;font-size:13px;color:var(--l3)}
.ac-item .ac-out{color:var(--l2)}
.ac-need{color:var(--need)!important}
.ac-good{color:var(--good)}
.ac-event{display:flex;gap:8px;padding:6px 12px;font-size:13px;color:var(--l3)}
.ac-h h2{margin:0 0 4px;font-size:22px;color:var(--l1)}
.ac-sub{color:var(--l3);font-size:14px;margin:0}
.ac-ask{margin:8px 0 0}
.ac-facts{display:grid;grid-template-columns:repeat(auto-fit,minmax(140px,1fr));gap:12px 16px;margin:16px 0 0;padding:16px;border-top:1px solid var(--line);border-bottom:1px solid var(--line)}
.ac-facts{padding-inline:0!important}
.ac-facts dt{font-size:13px;color:var(--l3)}
.ac-facts dd{margin:0;color:var(--l1);font-size:15px;font-weight:600}
.ac-sec{margin-top:28px}
.ac-sec>h3,.ac-bar h3{margin:0 0 8px;font-size:17px;font-weight:600;color:var(--l1)}
.ac-notes{list-style:none;margin:0;padding:0}
.ac-notes li{display:flex;gap:12px;padding:8px 0;color:var(--l1);font-size:16px}
.ac-notes strong{display:inline-block;min-width:64px;flex:none}
.ac-good>.ac-ic,.ac-good>strong{color:var(--good)}
.ac-warn>.ac-ic,.ac-warn>strong{color:var(--lamp)}
.ac-bad>.ac-ic,.ac-bad>strong{color:var(--need)}
.ac-root .ac-row,.ac-root .ac-file{display:flex;align-items:center;gap:8px;width:100%;text-align:left;min-height:36px;padding:6px 8px;border-radius:8px}
.ac-root .ac-row[aria-expanded=true],.ac-root .ac-file[aria-expanded=true]{background:var(--plane)}
.ac-file b{color:var(--l1);font-weight:600;overflow-wrap:anywhere}
.ac-grow{flex:1;min-width:0;overflow-wrap:anywhere}
.ac-chev{transition:transform .15s;color:var(--l4)}
[aria-expanded=true]>.ac-chev{transform:rotate(90deg)}
.ac-time{width:64px;flex:none;font-size:13px;color:var(--l3);font-variant-numeric:tabular-nums}
.ac-kind{display:flex;align-items:center;gap:6px;width:104px;flex:none;font-size:13px;color:var(--l3)}
.ac-title{color:var(--l1)}
.ac-dur{width:64px;flex:none;text-align:right;font-size:13px;color:var(--l3);font-variant-numeric:tabular-nums}
.ac-tag{font-size:13px;font-weight:600;color:var(--need);margin-left:8px;white-space:nowrap}
.ac-quiet{display:flex;gap:8px;padding:2px 8px;font-size:13px;color:var(--l3)}
.ac-quiet .ac-chev{display:none}
.ac-fold{color:var(--l3);font-size:13px}.ac-root .ac-fold{min-height:28px;padding-block:2px}.ac-root .ac-fold[aria-expanded=true]{background:none}
.ac-helper{margin-left:28px}
.ac-pane{padding:4px 8px 12px 80px;min-width:0}
.ac-pane h4{margin:10px 0 4px;font-size:13px;font-weight:600;color:var(--l3)}
.ac-pane p{margin:0 0 8px;overflow-wrap:anywhere}
.ac-pane pre,.ac-diff{margin:0;padding:10px 12px;background:var(--ground);border-radius:8px;font:13px/1.55 'JetBrains Mono',ui-monospace,monospace;white-space:pre-wrap;overflow-wrap:anywhere;max-height:320px;overflow:auto;color:var(--l2);user-select:text}
.ac-diff span{display:block;min-height:1.55em}
.ac-add{background:var(--add-bg);color:var(--add)}
.ac-del{background:var(--del-bg);color:var(--del)}
.ac-cmd{display:flex;gap:8px;align-items:flex-start}
.ac-cmd pre{flex:1;min-width:0}
.ac-root .ac-btn{min-height:32px;padding:0 12px;border-radius:8px;background:var(--raised);font-size:14px;color:var(--l1)}
.ac-pane a{color:var(--lamp);display:block;overflow-wrap:anywhere;padding:2px 0}
.ac-bar{display:flex;flex-wrap:wrap;align-items:center;gap:8px;margin-bottom:8px}
.ac-bar h3{flex:1;margin:0}
.ac-root .ac-btn[aria-pressed=true]{box-shadow:inset 0 0 0 1px var(--lamp);font-weight:600}
.ac-empty{padding:24px 12px;color:var(--l3)}
.ac-phone{height:auto;min-height:100%;font-size:16px}
.ac-phone .ac-top{padding:12px 16px;gap:8px}
.ac-phone .ac-search{width:auto;margin:0 16px 8px}
.ac-phone .ac-search input{height:48px;font-size:16px}
.ac-phone .ac-chips{flex-wrap:nowrap;overflow-x:auto;padding:4px 16px 8px;overscroll-behavior:contain}
.ac-phone .ac-chip{height:40px;flex:none;position:relative;border-radius:20px}
.ac-phone .ac-chip::after{content:'';position:absolute;inset:-4px 0}
.ac-phone .ac-list{padding:0 4px 32px}
.ac-phone .ac-event{padding:8px 12px}
.ac-root .ac-icon{width:48px;height:48px;display:grid;place-items:center;border-radius:24px;flex:none}
.ac-head{position:sticky;top:0;z-index:2;display:flex;align-items:center;gap:8px;padding:4px 8px;background:var(--ground)}
.ac-head b{color:var(--l1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.ac-phone .ac-detail{padding:8px 16px 48px}
.ac-phone .ac-sec{margin-top:36px}
.ac-phone .ac-sec>h3,.ac-phone .ac-bar h3{font-size:20px}
.ac-phone .ac-bar h3{flex-basis:100%}
.ac-phone .ac-btn{min-height:48px;padding:0 16px}
.ac-phone .ac-row,.ac-phone .ac-file{min-height:56px}
.ac-phone .ac-row{flex-wrap:wrap;row-gap:0;margin-bottom:4px}
.ac-phone .ac-row .ac-grow{order:-1;flex-basis:calc(100% - 32px)}
.ac-phone .ac-row .ac-chev{order:-1}
.ac-phone .ac-time,.ac-phone .ac-kind,.ac-phone .ac-dur{width:auto;margin-right:8px}
.ac-phone .ac-quiet{padding:8px}
.ac-phone .ac-helper{margin-left:16px}
.ac-phone .ac-fold .ac-time{display:none}.ac-root.ac-phone .ac-fold{min-height:48px;flex-wrap:nowrap}.ac-phone .ac-fold .ac-grow,.ac-phone .ac-fold .ac-chev{order:0}
.ac-phone .ac-pane{padding:4px 0 16px}
.ac-phone .ac-cmd{flex-direction:column;align-items:stretch}
.ac-phone .ac-pane a{padding:14px 0}
.ac-phone button:active{background:var(--lamp-soft)}
@media (prefers-reduced-motion:reduce){.ac-chev{transition:none}}
/* Mac: the shared frame */
.ac-root.ac-mac{display:grid;grid-template-columns:calc(var(--list) + var(--gap)) minmax(160px,1fr) auto minmax(120px,264px);grid-template-rows:auto auto minmax(0,1fr);width:var(--frame);margin:0 auto;padding-top:var(--top);font-size:14px}
.ac-mac .ac-top{display:contents}
.ac-mac .ac-top h1{grid-area:1/1;font-size:28px;line-height:36px;margin:0 0 24px}
.ac-mac .ac-name{grid-area:1/2;min-width:0}.ac-mac .ac-name h2{margin:0;font-size:28px;line-height:36px;font-weight:600;color:var(--l1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.ac-mac .ac-search{grid-area:1/4;align-self:start;width:auto;height:36px;margin-left:8px}
.ac-mac .ac-chips{grid-area:1/3;align-self:start;flex-wrap:nowrap;gap:8px;padding:0;margin-left:16px}
.ac-mac.ac-root .ac-chip{display:flex;align-items:center;gap:8px;height:36px;border-radius:18px;padding:0 12px}.ac-mac .ac-chip .ac-ic{width:16px;height:16px;color:var(--l3)}
.ac-mac.ac-root .ac-chips .ac-btn{height:36px}
.ac-mac .ac-body{grid-area:3/1/4/-1;grid-template-columns:var(--list) minmax(0,1fr);grid-template-rows:minmax(0,1fr);column-gap:var(--gap)}
.ac-mac .ac-list,.ac-mac .ac-detail{padding-bottom:var(--bottom)}
.ac-mac .ac-day{margin:0 0 12px;line-height:16px}
.ac-mac.ac-root .ac-item{width:calc(100% + 24px);margin:0 -12px;padding:8px 12px;min-height:80px;line-height:20px}.ac-mac .ac-item b{font-size:16px;font-weight:500;line-height:24px}.ac-mac .ac-item[aria-current=true]::before{top:16px;bottom:16px}
.ac-mac .ac-event{padding:8px 0;line-height:20px}
.wide .ac-mac .ac-detail{display:grid;grid-template-columns:minmax(0,5fr) minmax(0,7fr);column-gap:var(--gap);align-content:start;align-items:start}
.wide .ac-mac .ac-detail>.ac-sec{margin-top:0}.wide .ac-mac .ac-detail>.ac-empty{grid-column:1/-1}
.ac-mac .ac-ask{margin-top:8px;font-size:16px;line-height:24px;color:var(--l1)}
.ac-mac .ac-sec{margin-top:40px}.ac-mac .ac-sec>h3,.ac-mac .ac-bar h3{font-size:20px;line-height:28px;margin:0 0 12px}.ac-mac .ac-bar{margin-bottom:12px}.ac-mac .ac-bar h3{margin:0}
.ac-mac .ac-facts{margin-top:24px;padding-block:16px;gap:16px}.ac-mac .ac-facts dd{font-size:16px}.ac-mac small{font-size:13px}
.ac-mac.ac-root .ac-row,.ac-mac.ac-root .ac-file{width:calc(100% + 24px);margin:0 -12px;min-height:48px;padding:8px 12px}
.ac-mac .ac-quiet{margin:0 -12px;padding:8px 12px}.ac-mac .ac-helper{margin-left:32px}.ac-mac .ac-pane{padding:8px 0 16px 72px}.ac-mac .ac-pane h4{margin:8px 0;font-size:13px}
.ac-mac .ac-empty{padding:0}
`;

  function mount(el, ctx) {
    const phone = !!ctx.phone, esc = window.Chat.esc, L = window.Logs;
    const runs = [...((L && L.runs) || [])].reverse(), events = (L && L.events) || [];
    const st = { sel: runs[0] && runs[0].id, page: false, filter: 'all', q: '', all: false, open: {}, search: false, listTop: 0 };

    const hl = (v) => {
      const s = String(v ?? ''), q = st.q.toLowerCase();
      if (!q) return esc(s);
      const low = s.toLowerCase();
      let out = '', i = 0, j;
      while ((j = low.indexOf(q, i)) >= 0) { out += esc(s.slice(i, j)) + `<mark>${esc(s.slice(j, j + q.length))}</mark>`; i = j + q.length; }
      return out + esc(s.slice(i));
    };
    const has = (...v) => !st.q || v.flat(3).some((x) => String(x ?? '').toLowerCase().includes(st.q.toLowerCase()));
    const hay = (s) => [s.title, s.cmd, s.out, s.file, s.diff, s.links, s.detail, s.blocked, s.text];

    // Everything that happened in one run, by the clock: steps, what it said, and tokens per reply.
    const timeline = (r) => [
      ...r.run.steps,
      ...(r.run.said || []).map(([t, text]) => ({ t, end: t, kind: 'said', title: text.replace(/[`*]|\[|\]\([^)]*\)/g, ''), text })),
      ...(r.run.turns || []).map((u) => ({ t: u.end, end: u.end, kind: 'tokens', quiet: 1, who: u.who, title: `${num(u.in)} read (${num(u.cached)} from memory)${u.out == null ? '' : `, ${num(u.out)} written`}` })),
    ].map((s, n) => ({ ...s, key: `${r.id}:${n}` })).sort((a, b) => a.t - b.t);
    const lines = new Map(runs.map((r) => [r.id, timeline(r)]));

    const writes = (r, s) => s.cmd && !s.blocked && />|write_text|tee /.test(s.cmd) && r.run.found.some((f) => !f.reported && s.cmd.includes(f.file));
    const inFilter = (r, s, f = st.filter) => (f === 'all' ? true : f === 'files' ? !!(s.diff || s.kind === 'change' || writes(r, s))
      : f === 'cmd' ? s.kind === 'run' : f === 'web' ? s.kind === 'web' : f === 'trouble' ? !!(s.blocked || s.failed) : false);
    const runShown = (r) => {
      if (st.filter === 'app') return false;
      if (st.filter === 'files' && !r.run.found.length) return false;
      if (st.filter !== 'all' && st.filter !== 'files' && !r.run.steps.some((s) => inFilter(r, s))) return false;
      return has(r.title, r.ask, r.ai, r.notes.map((n) => n.text), r.run.found.map((f) => [f.file, f.diff]), lines.get(r.id).map(hay));
    };
    const eventsShown = () => (st.filter === 'all' || st.filter === 'app' ? events.filter((e) => has(e.what, e.more, e.device)) : []);
    const count = (f) => {
      const steps = (test) => runs.reduce((a, r) => a + r.run.steps.filter((s) => test(r, s)).length, 0);
      return f === 'all' ? runs.length + events.length : f === 'app' ? events.length : f === 'files' ? runs.reduce((a, r) => a + r.run.found.length, 0) : steps((r, s) => inFilter(r, s, f));
    };

    const blockedCount = (r) => r.run.steps.filter((s) => s.blocked).length;
    const outcome = (r) => {
      const f = r.run.found.length, b = blockedCount(r);
      return f ? plural(f, 'file') + ' changed' : b ? plural(b, 'step') + ' blocked' : 'No files changed';
    };
    const ended = (r) => (r.run.end === 'done' ? 'Done' : r.run.end === 'failed' ? 'Failed' : 'Stopped');

    const diff = (d) => `<div class="ac-diff">${d.map((l) => `<span class="${l[0] === '+' ? 'ac-add' : l[0] === '-' ? 'ac-del' : ''}">${l[0] === ' ' ? ' ' : esc(l[0])}${hl(l.slice(1))}</span>`).join('')}</div>`;
    const isOpen = (key, auto) => st.open[key] ?? auto;

    const stepBody = (s) => {
      let h = '';
      if (s.blocked) h += `<h4>Why it was blocked</h4><p class="ac-need">${hl(s.blocked)}</p>`;
      if (s.cmd) h += `<h4>${s.kind === 'web' ? 'Searched for' : 'Command'}</h4><div class="ac-cmd"><pre>${hl(s.cmd)}</pre>${s.kind === 'web' ? '' : `<button class="ac-btn" data-copy="${esc(s.key)}">Copy</button>`}</div>`;
      if (s.detail) h += `<p>${hl(s.detail)}</p>`;
      if (s.text) h += `<h4>In its own words</h4><div>${st.q ? `<p>${hl(s.text)}</p>` : window.Chat.html(s.text)}</div>`;
      if (s.diff) h += `<h4>What changed</h4>${diff(s.diff)}`;
      if (s.out) h += `<h4>${s.kind === 'think' ? 'In its own words' : s.kind === 'helper' ? 'What the helper was asked' : 'Output'}</h4><pre>${hl(s.out)}</pre>`;
      if (s.links) h += `<h4>Links</h4>${s.links.map(([t, u]) => (/^https?:\/\//i.test(u) ? `<a href="${esc(u)}" target="_blank" rel="noopener noreferrer">${hl(t)}<br><small>${hl(u)}</small></a>` : `<p>${hl(t)} ${hl(u)}</p>`)).join('')}`;
      if (s.exit != null) h += `<p>Exit code ${esc(s.exit)}</p>`;
      return h;
    };

    const stepsHtml = (r) => {
      const narrowed = st.filter !== 'all' || !!st.q;
      let prev = 0, helperEnd = 0, out = '', idle = null;
      // A run of thinking and waiting becomes one quiet line between real steps.
      const flush = () => {
        if (!idle) return;
        const { key, ms, inner, indent } = idle, open = isOpen(key, false), label = ms >= 100 ? `Thought for ${L.dur(ms)}` : 'Thought about it';
        out += `<div class="${indent}"><button class="ac-row ac-fold" data-open="${esc(key)}" data-k="${esc(key)}" aria-expanded="${open}"><span class="ac-time"></span><span class="ac-grow">${label}</span><span class="ac-chev">${ic(I.chev)}</span></button><div class="ac-pane" ${open ? '' : 'hidden'}>${inner}</div></div>`;
        idle = null;
      };
      const think = (s, ms, html, indent) => { idle ??= { key: `${s.key}:t`, ms: 0, inner: '', indent }; idle.ms += ms; idle.inner += html; };
      for (const s of lines.get(r.id)) {
        if (!s.who && helperEnd) { prev = Math.max(prev, helperEnd); helperEnd = 0; }
        const gap = s.kind === 'tokens' ? 0 : s.t - prev;
        if (s.kind === 'helper') { helperEnd = s.end; prev = s.t; } else if (s.kind !== 'tokens') prev = Math.max(prev, s.end);
        const indent = s.who ? ' ac-helper' : '';
        if (gap > 1000 && !narrowed && s.kind !== 'think') think(s, gap, `<p class="ac-sub">Waited ${L.dur(gap)}</p>`, indent);
        const matched = st.q && has(hay(s));
        if (narrowed) { if (!inFilter(r, s) || (st.q && !matched)) continue; } else if (!st.all && (s.quiet || s.kind === 'app' || s.kind === 'tokens')) continue;
        const dur = s.end - s.t, body = stepBody(s);
        const title = s.kind === 'think' ? (dur > 1000 ? `Thinking, ${L.dur(dur)}` : 'Thinking') : s.title;
        const tag = s.blocked ? 'Blocked' : s.failed ? 'Failed' : '';
        const open = !!body && isOpen(s.key, narrowed && (st.filter !== 'all' || has(s.cmd, s.out, s.diff, s.links, s.detail, s.blocked, s.text)));
        const inner = `<span class="ac-time">+${L.dur(s.t)}</span><span class="ac-kind">${ic(I[s.kind] || I.app)}${KIND[s.kind] || 'Step'}</span><span class="ac-grow ${s.kind === 'think' ? '' : 'ac-title'}">${hl(title)}${tag ? `<span class="ac-tag">${tag}</span>` : ''}${s.who ? '<small class="ac-sub"> by the helper</small>' : ''}</span><span class="ac-dur">${dur > 0 && s.kind !== 'think' ? L.dur(dur) : ''}</span>`;
        if (s.kind === 'think' && !narrowed) { think(s, dur, `<p class="ac-sub">+${L.dur(s.t)}, ${title}</p>${body}`, indent); continue; }
        flush();
        out += body
          ? `<div class="${indent}"><button class="ac-row" data-open="${esc(s.key)}" data-k="${esc(s.key)}" aria-expanded="${open}">${inner}<span class="ac-chev">${ic(I.chev)}</span></button><div class="ac-pane" ${open ? '' : 'hidden'}>${body}</div></div>`
          : `<div class="ac-quiet${indent}">${inner}</div>`;
      }
      flush();
      return out || '<p class="ac-empty">No steps match. The match is in the title, notes or files above.</p>';
    };

    const detailHtml = (r) => {
      const R = r.run, share = R.tokens_in ? Math.round((R.cached / R.tokens_in) * 100) : 0;
      const facts = [['Outcome', `${ended(r)}, ${outcome(r)}`], ['Started', `Today ${esc(r.at)}`], ['Took', L.dur(R.ms)], ['Cost', R.usd == null ? 'No price given' : L.usd(R.usd)],
        ['Tokens read', `${num(R.tokens_in)}<br><small class="ac-sub">${share}% from memory</small>`], ['Tokens written', num(R.tokens_out)]];
      const factsHtml = `<dl class="ac-facts">${facts.map(([k, v]) => `<div><dt>${k}</dt><dd>${v}</dd></div>`).join('')}</dl>`;
      const files = R.found.map((f) => {
        const key = `${r.id}:f:${f.file}`, open = isOpen(key, st.filter === 'files' || (!!st.q && has(f.file, f.diff)));
        const plus = f.diff.filter((l) => l[0] === '+').length, minus = f.diff.filter((l) => l[0] === '-').length;
        return `<div><button class="ac-file" data-open="${esc(key)}" data-k="${esc(key)}" aria-expanded="${open}"><span class="ac-chev">${ic(I.chev)}</span><span class="ac-grow"><b>${hl(f.file)}</b> <span class="ac-sub">${esc(f.how)}</span>${f.reported === false ? '<span class="ac-tag">Not reported by the AI</span>' : ''}</span><span class="ac-good">+${plus}</span><span class="ac-need">-${minus}</span></button><div class="ac-pane" ${open ? '' : 'hidden'}>${diff(f.diff)}</div></div>`;
      }).join('');
      return `<div class="ac-col"><header class="ac-h">${phone ? `<h2>${hl(r.title)}</h2>` : ''}<p class="ac-sub">${hl(r.ai)}, ${esc(R.model || 'model not given')}</p><p class="ac-ask"><span class="ac-sub">You asked: </span>${hl(r.ask)}</p>
<section class="ac-sec"><h3>What really happened</h3><ul class="ac-notes">${r.notes.length ? r.notes.map((n) => `<li class="ac-${n.level}">${ic(I[n.level])}<strong>${LEVEL[n.level]}</strong><span>${hl(n.text)}</span></li>`).join('') : '<li>Nothing unusual was found.</li>'}</ul></section>
${phone ? '' : factsHtml}</header>
<section class="ac-sec"><h3>Files changed</h3>${files || '<p class="ac-sub">No files on this Mac were changed.</p>'}</section></div>
<section class="ac-sec"><div class="ac-bar"><h3>Every step</h3><button class="ac-btn" data-all="0" data-k="main" aria-pressed="${!st.all}">Main steps</button><button class="ac-btn" data-all="1" data-k="every" aria-pressed="${st.all}">Everything</button><button class="ac-btn" data-fold="1" data-k="openall">Open all</button><button class="ac-btn" data-fold="0" data-k="closeall">Close all</button></div>
${st.filter !== 'all' || st.q ? '<p class="ac-sub">Showing only the steps that match.</p>' : ''}${stepsHtml(r)}</section>${phone ? factsHtml : ''}`;
    };

    const listHtml = (shown) => {
      const ev = eventsShown();
      if (!shown.length && !ev.length) {
        return runs.length || events.length
          ? '<div class="ac-empty"><p>Nothing matches.</p><button class="ac-btn" data-reset="1" data-k="reset">Clear search and filters</button></div>'
          : '<p class="ac-empty">Nothing has happened yet. Tasks show here as soon as one starts.</p>';
      }
      // Newest first: tasks and app events share one clock.
      const rows = [
        ...shown.map((r, i) => ({ at: r.at, i, html: `<button class="ac-item" data-task="${esc(r.id)}" data-k="t:${esc(r.id)}" ${phone ? '' : `aria-current="${r.id === st.sel}"`}><b>${hl(r.title)}</b>${phone ? `<span class="ac-when">${esc(r.at)}</span>` : `<small>${hl(r.ai)}, ${esc(r.at)}, ${L.dur(r.run.ms)}</small>`}<small class="ac-out${!r.run.found.length && blockedCount(r) ? ' ac-need' : ''}">${ended(r)}, ${outcome(r)}${r.run.found.length && blockedCount(r) ? `, ${plural(blockedCount(r), 'step')} blocked` : ''}</small></button>` })),
        ...ev.map((e, i) => ({ at: e.at, i, html: `<div class="ac-event">${ic(I.app)}<span>${esc(e.at)} ${hl(e.what)}, ${hl(e.more)}</span></div>` })),
      ].sort((a, b) => b.at.localeCompare(a.at) || a.i - b.i);
      return `<h2 class="ac-day">Today</h2>${rows.map((x) => x.html).join('')}`;
    };

    el.innerHTML = `<div class="ac-root ${phone ? 'ac-phone' : 'ac-mac'}">
<div class="ac-top"><h1>Activity</h1>${phone ? `<button class="ac-icon" data-search="1" aria-label="Search" aria-expanded="false" style="position:absolute;right:20px;top:18px">${ic(I.search)}</button><button class="ac-icon" data-filters="1" aria-label="Filter" style="position:absolute;right:76px;top:18px">${ic('M4 6h16M7 12h10M10 18h4')}</button>` : '<div class="ac-h ac-name"></div>'}</div>
<label class="ac-search" ${phone ? 'hidden' : ''}>${ic(I.search)}<input type="search" aria-label="Search activity" placeholder="Search titles, commands, files"></label>
<div class="ac-chips" role="group" aria-label="Filter"></div><div class="ac-body"></div></div>`;
    const root = el.firstElementChild, $ = (s) => root.querySelector(s);
    const top = $('.ac-top'), search = $('.ac-search'), input = $('input'), chips = $('.ac-chips'), body = $('.ac-body');
    if (!phone) top.appendChild(search);
    const find = (k) => [...root.querySelectorAll('[data-k]')].find((n) => n.dataset.k === k);

    function render() {
      const focus = root.contains(document.activeElement) ? document.activeElement.dataset.k : null;
      const shown = runs.filter(runShown);
      if (!phone) chips.innerHTML = `${st.filter === 'all' ? '' : `<button class="ac-chip" data-filter="all" data-k="chip" aria-pressed="true" aria-label="Remove filter: ${FILTERS.find((x) => x[0] === st.filter)[1]}">${FILTERS.find((x) => x[0] === st.filter)[1]}${ic(I.close)}</button>`}<button class="ac-btn" data-fmenu="1" data-k="fmenu" aria-haspopup="menu">Filter</button>`;
      if (phone) chips.innerHTML = st.filter === 'all' ? '' : `<button class="ac-chip" data-filter="all" data-k="c:x" aria-label="Remove filter">${FILTERS.find((x) => x[0] === st.filter)[1]}<span>\u00d7</span></button>`;
      const paged = phone && st.page;
      top.hidden = chips.hidden = paged;
      search.hidden = paged || (phone && !st.search);
      if (phone) {
        const r = runs.find((x) => x.id === st.sel);
        body.innerHTML = paged && r
          ? `<div class="ac-head"><button class="ac-icon" data-back="1" data-k="back" aria-label="Back">${ic(I.back)}</button><b>${esc(r.title)}</b></div><div class="ac-detail">${detailHtml(r)}</div>`
          : `<div class="ac-list">${listHtml(shown)}</div>`;
      } else {
        const keep = ['.ac-list', '.ac-detail'].map((s) => $(s)?.scrollTop || 0), was = $('.ac-detail')?.dataset.id;
        const r = shown.find((x) => x.id === st.sel) || shown[0];
        if (r) st.sel = r.id;
        body.innerHTML = `<nav class="ac-list" aria-label="Tasks">${listHtml(shown)}</nav><main class="ac-detail" data-id="${r ? esc(r.id) : ''}">${r ? detailHtml(r) : `<p class="ac-empty">${st.filter === 'app' ? 'App and device events are listed on the left.' : 'No task to show.'}</p>`}</main>`;
        $('.ac-name').innerHTML = r ? `<h2>${hl(r.title)}</h2>` : '';
        $('.ac-list').scrollTop = keep[0];
        if (r && was === r.id) $('.ac-detail').scrollTop = keep[1];
      }
      if (focus) find(focus)?.focus({ preventScroll: true });
    }

    const setOpen = (btn, open) => { st.open[btn.dataset.open] = open; btn.setAttribute('aria-expanded', open); btn.nextElementSibling.hidden = !open; };

    function onClick(e) {
      const b = e.target.closest('button');
      if (!b || !root.contains(b)) return;
      const d = b.dataset;
      if (d.fmenu) {
        const r = b.getBoundingClientRect();
        window.Menu.show(FILTERS.map(([id, name]) => ({ label: name, key: String(count(id)), check: st.filter === id, run: () => { st.filter = id; st.open = {}; render(); find('fmenu')?.focus({ preventScroll: true }); } })), r.left, r.bottom + 8);
        if (!e.detail) dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown' })); // opened by keyboard: light the first line
      } else if (d.open) setOpen(b, b.getAttribute('aria-expanded') !== 'true');
      else if (d.copy) {
        const s = [...lines.values()].flat().find((x) => x.key === d.copy);
        Promise.resolve(navigator.clipboard?.writeText(s.cmd) ?? Promise.reject()).then(() => ctx.toast('Command copied'), () => ctx.toast('Could not copy the command'));
      } else if (d.task) {
        st.sel = d.task;
        if (phone) { st.listTop = el.scrollTop; st.page = true; render(); el.scrollTop = 0; find('back')?.focus({ preventScroll: true }); } else render();
      } else if (d.back) { st.page = false; render(); el.scrollTop = st.listTop; find(`t:${st.sel}`)?.focus({ preventScroll: true }); }
      else if (d.filters) { const s = ctx.sheet({ title: 'Filter', html: FILTERS.map(([id, name]) => `<button data-f="${id}" style="display:flex;justify-content:space-between;width:100%;min-height:56px;align-items:center;font-size:16px;color:var(--l1)"><span>${name}${st.filter === id ? ', shown now' : ''}</span><span>${count(id)}</span></button>`).join('') }); s.el.onclick = (ev) => { const x = ev.target.closest('[data-f]'); if (!x) return; st.filter = x.dataset.f; st.open = {}; s.close(); render(); }; }
      else if (d.filter) { st.filter = d.filter; st.open = {}; render(); if (!phone) find('fmenu')?.focus({ preventScroll: true }); }
      else if (d.all) { st.all = d.all === '1'; render(); }
      else if (d.fold) root.querySelectorAll('.ac-detail .ac-row[data-open]').forEach((n) => setOpen(n, d.fold === '1'));
      else if (d.search) {
        st.search = !st.search;
        if (!st.search) st.q = input.value = '';
        b.setAttribute('aria-expanded', st.search);
        b.setAttribute('aria-label', st.search ? 'Close search' : 'Search');
        b.innerHTML = ic(st.search ? I.close : I.search);
        render();
        if (st.search) input.focus();
      } else if (d.reset) { st.q = input.value = ''; st.filter = 'all'; st.open = {}; render(); }
    }
    function onInput() { st.q = input.value.trim(); st.open = {}; render(); }
    function onKey(e) {
      if (phone || !/^Arrow/.test(e.key)) return;
      const a = document.activeElement, up = e.key === 'ArrowUp', down = e.key === 'ArrowDown';
      let to;
      if (a === input) { if (down) to = $('.ac-item'); }
      else if (a.matches('.ac-item, .ac-row, .ac-file')) {
        if (up || down) {
          const all = [...root.querySelectorAll(a.matches('.ac-item') ? '.ac-item' : '.ac-detail .ac-file, .ac-detail .ac-row')];
          to = all[all.indexOf(a) + (down ? 1 : -1)] || a;
        } else if (e.key === 'ArrowRight' && a.matches('.ac-item')) to = $('.ac-detail .ac-file, .ac-detail .ac-row');
        else if (e.key === 'ArrowLeft' && !a.matches('.ac-item')) to = $('.ac-item[aria-current=true]');
      }
      if (to) { e.preventDefault(); to.focus(); to.scrollIntoView({ block: 'nearest' }); }
    }

    el.addEventListener('click', onClick);
    el.addEventListener('keydown', onKey);
    input.addEventListener('input', onInput);
    render();
    return {
      refresh: render,
      unmount() { el.removeEventListener('click', onClick); el.removeEventListener('keydown', onKey); el.innerHTML = ''; },
    };
  }

  (window.Screens ??= {}).activity = { css, mount };
})();
