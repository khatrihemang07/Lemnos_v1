// PROTOTYPE. Analysis: three questions, each answered in its heading. Needs chat.js (Chat.esc) and logs.js (Logs).
(() => {
  const AIS = ['Claude', 'Codex', 'Command Code'], VAR = { Claude: '--claude', Codex: '--codex', 'Command Code': '--command' };
  const esc = (s) => window.Chat.esc(String(s ?? ''));
  const L = () => window.Logs, usd = (n) => L().usd(n), dur = (s) => L().dur(s * 1000);
  const join = (a) => (a.length < 2 ? a.join('') : `${a.slice(0, -1).join(', ')} and ${a.at(-1)}`);
  const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;
  const key = (ai) => `<i class="an-key" style="background:var(${VAR[ai]})" aria-hidden="true"></i>`;
  const short = (d) => new Date(d + 'T00:00Z').toLocaleDateString('en-GB', { day: 'numeric', month: 'short', timeZone: 'UTC' });
  const weekday = (d) => new Date(d + 'T00:00Z').toLocaleDateString('en-GB', { weekday: 'short', timeZone: 'UTC' });
  const when = (d) => { const n = L().dayName(d); return n === 'Today' || n === 'Yesterday' ? n.toLowerCase() : 'on ' + n; };
  const END = { done: 'Finished', failed: 'Failed', stopped: 'Stopped' };

  /* ---- words ---- */
  function costHead(r, days, ai, day) {
    const who = ai ? ` with ${ai}` : '';
    if (day) return `${usd(r.cost)}${who} ${when(day)}, for ${plural(r.tasks, 'task')}.`;
    const per = days === 7 ? ['this week', 'last week'] : ['in the last 30 days', 'in the 30 days before'];
    const d = r.cost - r.before;
    const cmp = !r.before ? 'nothing to compare with yet' : Math.abs(d) < 0.005 ? `the same as ${per[1]}` : `${usd(Math.abs(d))} ${d < 0 ? 'less' : 'more'} than ${per[1]}`;
    return `${usd(r.cost)}${who} ${per[0]}, ${cmp}.`;
  }
  function adviceHead(rows) {
    const used = rows.filter((a) => a.tasks), fair = used.filter((a) => a.tasks >= 5);
    if (!used.length) return 'No tasks here to compare.';
    if (fair.length < 2) {
      if (used.length === 1) { const a = used[0]; return a.tasks < 5 ? `Too few ${a.ai} tasks to judge, only ${a.tasks}.` : `${a.ai} finished ${Math.round(a.rate * 100)}% of ${a.tasks} tasks. Choose All to compare.`; }
      return 'Too few tasks to say which AI is better.';
    }
    const top = Math.max(...fair.map((a) => Math.round(a.rate * 100))), best = fair.filter((a) => Math.round(a.rate * 100) === top);
    const low = Math.min(...fair.map((a) => a.perTask)), cheap = fair.find((a) => a.perTask === low);
    let s = best.length > 1 ? `${join(best.map((a) => a.ai))} finish equally often. ${cheap.ai} is cheapest.`
      : best[0] === cheap ? `${cheap.ai} finishes most and is cheapest.` : `${best[0].ai} finishes most. ${cheap.ai} is cheapest.`;
    const few = used.filter((a) => a.tasks < 5);
    if (few.length) s += ` Too few ${join(few.map((a) => a.ai))} tasks to judge.`;
    return s;
  }
  function troubleHead(r) {
    if (!r.tasks) return 'No tasks ran, so nothing went wrong.';
    if (!r.failed) return `Nothing failed in ${plural(r.tasks, 'task')}.`;
    const g = groups(r.trouble), top = g[0], tie = g[1] && g[1][1].length === top[1].length;
    const head = `${r.failed} of ${plural(r.tasks, 'task')} failed`;
    return g.length === 1 ? `${head}: ${top[0].toLowerCase()}.` : tie ? `${head}, with no single main reason.` : `${head}, most often: ${top[0].toLowerCase()}.`;
  }
  const groups = (l) => { const m = new Map(); l.forEach((t) => { const k = t.why || 'No reason given'; if (!m.has(k)) m.set(k, []); m.get(k).push(t); }); return [...m].sort((a, b) => b[1].length - a[1].length); };

  /* ---- chart ---- */
  const nice = (max) => { const raw = (max || 1) / 2.5, p = 10 ** Math.floor(Math.log10(raw)), step = [1, 2, 2.5, 5, 10].map((k) => k * p).find((v) => v >= raw - 1e-9); return { step, top: Math.max(step, Math.ceil((max || 1) / step - 1e-9) * step) }; };
  const money = (v, step) => '$' + v.toFixed(step % 1 ? 2 : 0);
  const dayLabel = (d) => `${L().dayName(d.day)}: ${d.tasks ? `${usd(d.cost)}, ${plural(d.tasks, 'task')}. ${AIS.filter((a) => d.byAi[a]).map((a) => `${a} ${usd(d.byAi[a])}`).join(', ')}` : 'no tasks'}`;

  function chartSvg(byDay, width, height, day, phone, grow) {
    const n = byDay.length, axis = 40, T = 10, B = phone ? 40 : 34;
    const scroll = phone && n > 7, plotW = scroll ? n * 40 : Math.max(60, width - axis), slot = plotW / n;
    const bw = Math.max(4, Math.min(slot - (phone ? 6 : n > 7 ? 5 : 16), 56)), H = height - T - B;
    const { step, top } = nice(Math.max(...byDay.map((d) => d.cost))), y = (v) => T + H - (v / top) * H;
    const avg = byDay.reduce((a, d) => a + d.cost, 0) / n;
    const ticks = []; for (let v = 0; v <= top + 1e-9; v += step) ticks.push(v);
    const grid = (w) => ticks.map((v) => `<line class="an-grid" x1="0" x2="${w}" y1="${y(v)}" y2="${y(v)}"/>`).join('');
    const every = scroll || slot >= 34 ? 1 : Math.ceil(38 / slot);
    const bars = byDay.map((d, i) => {
      const x = i * slot + (slot - bw) / 2, cx = i * slot + slot / 2, parts = AIS.filter((a) => d.byAi[a] > 0);
      let base = T + H, seg = '';
      parts.forEach((a, j) => {
        const h = (d.byAi[a] / top) * H, gap = j ? 2 : 0, hh = Math.max(1, h - gap), yy = base - gap - hh, rr = j === parts.length - 1 ? Math.min(4, hh, bw / 2) : 0;
        seg += `<path style="fill:var(${VAR[a]})" d="M${x} ${yy + hh}V${yy + rr}q0 ${-rr} ${rr} ${-rr}H${x + bw - rr}q${rr} 0 ${rr} ${rr}V${yy + hh}Z"/>`;
        base -= h;
      });
      const on = day === d.day, label = (i % every === (n - 1) % every) || on;
      const t1 = n <= 7 ? (i === n - 1 ? 'Today' : weekday(d.day)) : String(+d.day.slice(8));
      const t2 = n <= 7 ? String(+d.day.slice(8)) : (i === 0 || d.day.endsWith('-01') ? short(d.day).split(' ')[1] : '');
      return `<g class="an-day${on ? ' an-on' : day ? ' an-off' : ''}" role="button" data-day="${d.day}" tabindex="${on || (!day && i === n - 1) ? 0 : -1}" aria-pressed="${on}" aria-label="${esc(dayLabel(d))}">
        <rect class="an-hit" x="${i * slot}" y="0" width="${slot}" height="${height}"/><g class="${grow ? 'an-grow' : ''}" style="transform-origin:0 ${T + H}px">${seg}</g>
        ${label ? `<text class="an-x" x="${cx}" y="${T + H + 17}">${t1}</text>` : ''}${label && t2 && phone ? `<text class="an-x an-x2" x="${cx}" y="${T + H + 33}">${t2}</text>` : ''}${label && t2 && !phone ? `<text class="an-x an-x2" x="${cx}" y="${T + H + 31}">${t2}</text>` : ''}</g>`;
    }).join('');
    const yl = `<svg class="an-axis" width="${axis}" height="${height}" aria-hidden="true">${ticks.map((v) => `<text x="${phone ? axis - 6 : 0}" y="${y(v) + 4.5}">${money(v, step)}</text>`).join('')}</svg>`;
    const plot = `<svg class="an-plot" width="${plotW}" height="${height}" role="group" aria-label="Cost by day. Arrow keys move between days.">${grid(plotW)}${bars}<line class="an-avg" x1="0" x2="${plotW}" y1="${y(avg)}" y2="${y(avg)}"/></svg>`;
    return { html: `${yl}<div class="an-scroll${scroll ? ' an-wide' : ''}">${plot}</div>`, scroll, avg };
  }

  /* ---- sections ---- */
  function tableHtml(byDay, ai) {
    const cols = ai ? [ai] : AIS;
    return `<div class="an-tablewrap"><table><thead><tr><th scope="col">Day</th>${cols.map((a) => `<th scope="col">${a}</th>`).join('')}${ai ? '' : '<th scope="col">Total</th>'}<th scope="col">Tasks</th></tr></thead><tbody>${[...byDay].reverse().map((d) => `<tr><th scope="row">${esc(L().dayName(d.day))}</th>${cols.map((a) => `<td>${usd(d.byAi[a])}</td>`).join('')}${ai ? '' : `<td>${usd(d.cost)}</td>`}<td>${d.tasks}</td></tr>`).join('')}</tbody></table></div>`;
  }
  function compareHtml(rows) {
    if (!rows.length) return '<p class="an-empty">No tasks in this choice.</p>';
    const fair = rows.filter((a) => a.tasks >= 5);
    const M = [
      { name: 'Finished without trouble', v: (a) => Math.round(a.rate * 100), show: (a) => `${Math.round(a.rate * 100)}%`, pick: Math.max, bar: true },
      { name: 'Usual time', v: (a) => a.secs, show: (a) => dur(a.secs), pick: Math.min },
      { name: 'Cost per task', v: (a) => +a.perTask.toFixed(2), show: (a) => usd(a.perTask), pick: Math.min },
      { name: 'Tasks', v: (a) => a.tasks, show: (a) => String(a.tasks) },
    ];
    const best = M.map((m) => (m.pick && fair.length > 1 ? m.pick(...fair.map(m.v)) : null));
    return `<div class="an-compare" style="--n:${rows.length}">${rows.map((a) => `<div class="an-ai"><h3>${key(a.ai)}${a.ai}</h3><dl>${M.map((m, i) => `<div class="an-m"><dt>${m.name}</dt><dd><span class="an-val">${m.show(a)}</span>${a.tasks >= 5 && best[i] === m.v(a) ? ' <em>best</em>' : ''}${m.bar ? `<span class="an-bar" aria-hidden="true"><i style="width:${m.v(a)}%;background:var(${VAR[a.ai]})"></i></span>` : ''}</dd></div>`).join('')}</dl>${a.tasks < 5 ? '<p class="an-sub">Too few tasks to judge</p>' : ''}</div>`).join('')}</div>`;
  }
  function troubleHtml(r, open) {
    const taskBtn = (t) => `<li><button class="an-task an-press" data-task="${esc(t.id)}"><span>${esc(t.title)}</span><span class="an-sub">${key(t.ai)}${t.ai}, ${esc(L().dayName(t.day))}</span></button></li>`;
    const fails = groups(r.trouble).map(([why, l]) => {
      const who = AIS.map((a) => ({ a, n: l.filter((t) => t.ai === a).length })).filter((x) => x.n);
      return `<li><button class="an-reason an-press" data-why="${esc(why)}" aria-expanded="${open.has(why)}"><span class="an-chev" aria-hidden="true"><svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M8 5l5 5-5 5"/></svg></span><span class="an-rtext"><span class="an-name">${esc(why)}</span><span class="an-sub">${who.map((x) => `${key(x.a)}${x.a} ${x.n}`).join('<span class="an-sp"></span>')}</span></span><b>${plural(l.length, 'task')}</b></button><ul class="an-sublist"${open.has(why) ? '' : ' hidden'}>${l.map(taskBtn).join('')}</ul></li>`;
    }).join('');
    const max = r.longest[0]?.secs || 1;
    return `${fails ? `<ul class="an-reasons">${fails}</ul>` : ''}${r.longest.length ? `<h3 class="an-h3">Longest tasks</h3><ul>${r.longest.map((t) => `<li><button class="an-long an-press" data-task="${esc(t.id)}"><span class="an-ltop"><span>${esc(t.title)}</span><b>${dur(t.secs)}</b></span><span class="an-bar" aria-hidden="true"><i style="width:${(t.secs / max) * 100}%;background:var(${VAR[t.ai]})"></i></span><span class="an-sub">${t.ai}, ${esc(L().dayName(t.day))}${t.end === 'done' ? '' : `, ${END[t.end].toLowerCase()}`}</span></button></li>`).join('')}</ul>` : ''}`;
  }
  const sheetHtml = (t) => `<dl class="an-detail">${[['AI', t.ai], ['Day', L().dayName(t.day)], ['Time', dur(t.secs)], ['Cost', usd(t.usd)], ['Files changed', t.files], ['Outcome', END[t.end]], ['Reason', t.why || (t.end === 'failed' ? 'No reason given' : t.end === 'stopped' ? 'No reason recorded' : 'Nothing went wrong')], ...(t.blocked ? [['Blocked steps', t.blocked]] : [])].map(([k, v]) => `<div><dt>${k}</dt><dd>${esc(v)}</dd></div>`).join('')}</dl>`;

  const css = `
.an{container:an/inline-size;max-width:1040px;margin:0 auto;padding:24px 32px 64px;color:var(--l2)}
.an-top{display:flex;flex-wrap:wrap;gap:12px 16px;align-items:center;justify-content:space-between;margin-bottom:8px}
.an h1{font-size:28px;line-height:1.2;color:var(--l1)}
.an-controls{display:flex;flex-wrap:wrap;gap:8px}
.an-seg{display:flex;gap:2px;padding:2px;background:var(--plane);border-radius:var(--r2)}
.an-seg button{min-height:32px;padding:4px 12px;border-radius:10px;font-size:14px;color:var(--l2);text-align:center;white-space:nowrap}
.an-seg button[aria-pressed=true]{background:var(--lit);color:var(--l1);font-weight:600;box-shadow:inset 0 -2px 0 var(--lamp)}
.an-sec{margin-top:32px}.an h2{font-size:19px;line-height:1.35;font-weight:600;color:var(--l1);margin-bottom:12px;text-wrap:balance}
.an h3{font-size:15px;font-weight:600;color:var(--l1)}.an-h3{margin:24px 0 4px}
.an-sub,.an-empty{font-size:13px;color:var(--l3)}
.an-key{display:inline-block;width:10px;height:10px;border-radius:3px;margin-right:6px}
.an-name{color:var(--l1)}
.an-line{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:4px 16px;min-height:44px}
.an-line p{color:var(--l1);font-size:15px}
.an-btn{min-height:32px;padding:4px 12px;border-radius:var(--r1);background:var(--raised);color:var(--l1);font-size:14px}
.an-chart{display:flex;width:100%}.an-scroll{flex:1;min-width:0}.an-wide{overflow-x:auto;overscroll-behavior:contain}
.an-chart svg{display:block;flex:none;font-size:13px;fill:var(--l3)}.an-axis text{text-anchor:end}
.an-grid{stroke:var(--edge);stroke-width:1;shape-rendering:crispEdges}.an-avg{stroke:var(--l2);stroke-width:1.5;stroke-dasharray:5 4;pointer-events:none}
.an-x{text-anchor:middle}.an-x2{fill:var(--l4)}.an-hit{fill:transparent}.an-day{cursor:pointer;outline:0}
.an-day path{transition:opacity 150ms}.an-day:not(.an-on) path{opacity:.82}.an-day.an-off path{opacity:.5}
.an-on .an-hit{fill:var(--lit)}.an-on .an-x{fill:var(--l1);font-weight:600}.an-day:focus-visible .an-hit{stroke:var(--lamp);stroke-width:2}
.an-grow{animation:an-grow 240ms cubic-bezier(.22,.8,.24,1) both}@keyframes an-grow{from{transform:scaleY(0)}}
.an-legend{display:flex;flex-wrap:wrap;align-items:center;gap:4px 16px;font-size:13px;margin-top:8px}
.an-dash{display:inline-block;width:18px;border-top:2px dashed var(--l2);vertical-align:middle;margin-right:6px}
.an-legend .an-btn{margin-left:auto}
.an-tablewrap{overflow-x:auto;margin-top:8px}.an table{width:100%;border-collapse:collapse;font-size:14px}
.an th,.an td{padding:6px 8px;text-align:right;border-bottom:1px solid var(--line);white-space:nowrap;font-weight:400}.an th:first-child{text-align:left}.an thead th{color:var(--l3);font-size:13px}
.an-split{display:grid;gap:0 40px}
@container an (min-width:820px){.an-split{grid-template-columns:1fr 1fr}}
.an-compare{display:grid;grid-template-columns:repeat(var(--n),minmax(0,1fr));gap:16px}
.an-ai h3{margin-bottom:8px}.an-m{min-height:64px;padding:6px 0}.an-m dt{font-size:13px;color:var(--l3);min-height:2.6em;line-height:1.3}
.an-val{font-size:18px;font-weight:600;color:var(--l1)}.an em{font-style:normal;font-size:13px;font-weight:600;color:var(--l1);background:var(--lamp-soft);padding:1px 6px;border-radius:6px}
.an-bar{display:block;height:8px;background:var(--plane);border-radius:4px;overflow:hidden;margin-top:4px}.an-bar i{display:block;height:100%;border-radius:4px}
.an-press{display:flex;width:100%;border-radius:var(--r1);padding:8px;min-height:48px;transition:background-color 200ms;touch-action:manipulation;-webkit-tap-highlight-color:transparent;user-select:none}
.an-press:active{background:var(--lamp-soft);transition-duration:60ms}
.an-reason{align-items:center;gap:8px}.an-reason b{color:var(--l1);white-space:nowrap}.an-rtext{flex:1;display:flex;flex-direction:column}
.an-chev{display:flex;color:var(--l3);transition:transform 200ms}[aria-expanded=true] .an-chev{transform:rotate(90deg)}
.an-sublist{padding-left:28px}.an-task,.an-long{flex-direction:column}.an-sp{display:inline-block;width:12px}
.an-ltop{display:flex;justify-content:space-between;gap:12px}.an-ltop b{color:var(--l1);white-space:nowrap}.an-long .an-bar{margin:4px 0 2px}
.an-detail div{display:flex;justify-content:space-between;gap:16px;padding:10px 0;border-bottom:1px solid var(--line)}.an-detail dt{color:var(--l3)}.an-detail dd{color:var(--l1);text-align:right}
@media(hover:hover){.an-phone-no .an-press:hover{background:var(--plane)}}
.an.an-phone{padding:16px 16px 48px}
.an-phone .an-top{display:contents}.an-phone h1{font-size:26px;margin-bottom:8px}
.an-phone .an-controls{position:sticky;top:0;z-index:2;background:var(--ground);margin:0 -16px;padding:4px 16px;flex-direction:column;gap:4px}
.an-phone .an-seg button{flex:1 1 auto;min-height:48px;padding:4px 6px;touch-action:manipulation;-webkit-tap-highlight-color:transparent;user-select:none}
.an-phone-no{padding-top:16px}.an-phone-no .an-sec{margin-top:14px}.an-phone-no h2{margin-bottom:6px}.an-phone-no .an-line{min-height:32px}.an-phone-no .an-legend{margin-top:2px}.an-phone-no .an-ai h3{margin-bottom:2px}.an-phone-no .an-m{min-height:0;padding:4px 0}.an-phone-no .an-m dt{min-height:0}.an-phone-no .an-seg{background:none}
.an-phone .an-btn{min-height:48px;padding:8px 16px}
.an-phone .an-line{min-height:56px}
.an-phone .an-chart svg{user-select:none;-webkit-tap-highlight-color:transparent}
.an-phone .an-plot{touch-action:pan-y}.an-phone .an-wide .an-plot{touch-action:pan-x pan-y}
.an-phone .an-compare{grid-template-columns:1fr;gap:24px}
.an-phone .an-ai dl{display:block}.an-phone .an-m{display:grid;grid-template-columns:1fr 1fr;gap:12px;align-items:center;min-height:40px}.an-phone .an-m dt{min-height:0}
.an-phone .an-press,.an-phone .an-task,.an-phone .an-long{font-size:16px}.an-phone .an-sublist li+li,.an-phone .an-reasons>li+li{margin-top:8px}
/* Mac: the shared frame */
.an.an-phone-no{width:var(--frame);max-width:none;margin:0 auto;padding:var(--top) 0 var(--bottom);font-size:14px}
.an-phone-no .an-top{min-height:36px;margin:0 0 24px;column-gap:16px}.an-phone-no h1{line-height:36px}
.an-phone-no .an-sec{margin-top:40px}.an-phone-no>.an-sec{margin-top:0}
.an-phone-no h2{font-size:20px;line-height:28px;margin-bottom:12px}.an-phone-no h3{font-size:16px;font-weight:500}.an-phone-no h3.an-h3{font-size:20px;line-height:28px;font-weight:600;margin:40px 0 12px}
.an-phone-no .an-line{min-height:32px}.an-phone-no .an-line p{font-size:14px}
.an-phone-no .an-axis text{text-anchor:start}
.an-phone-no .an-legend{margin-top:8px}.an-phone-no .an-val{font-size:20px}.an-phone-no .an em{padding:0 4px}
.an-phone-no .an-ai h3{margin-bottom:8px}.an-phone-no .an-m{padding:8px 0}
.an-phone-no .an-press{width:calc(100% + 24px);margin:0 -12px;padding:8px 12px}.an-phone-no .an-rtext,.an-phone-no .an-name{font-size:16px}.an-phone-no .an-rtext .an-sub{font-size:13px}.an-phone-no .an-long>.an-ltop,.an-phone-no .an-task>span:first-child{font-size:16px;font-weight:500}
.an-phone-no .an-sublist{padding-left:32px}
.an-phone-no th,.an-phone-no td{padding:8px}.an-phone-no th:first-child{padding-left:0}.an-phone-no th:last-child,.an-phone-no td:last-child{padding-right:0}
.wide .an-phone-no{display:grid;grid-template-columns:minmax(0,7fr) minmax(0,5fr);grid-template-rows:auto auto 1fr;column-gap:var(--gap);align-content:start;align-items:start}
.wide .an-phone-no .an-top{grid-area:1/1/2/-1}.wide .an-phone-no>.an-sec{grid-area:2/1}.wide .an-phone-no .an-split{display:contents}
.wide .an-phone-no [data-s=which]{grid-area:2/2/4/3;margin-top:0}.wide .an-phone-no [data-s=wrong]{grid-area:3/1}`;

  function mount(el, ctx) {
    const state = { days: 7, ai: '', day: null, table: false }, open = new Set(), phone = !!ctx.phone;
    let width = 0, grown = false, left = null, drag = null, swallow = false, sheet = null;
    const seg = (name, label, items) => `<div class="an-seg" role="group" aria-label="${label}">${items.map(([v, t]) => `<button class="an-press-s" data-${name}="${v}">${t}</button>`).join('')}</div>`;
    el.innerHTML = `<div class="an ${phone ? 'an-phone' : 'an-phone-no'}">
      <div class="an-top"><h1>Analysis</h1><div class="an-controls">${seg('days', 'Period', [[7, '7 days'], [30, '30 days']])}${phone ? '<button class="an-btn" data-aisheet aria-haspopup="dialog"></button>' : seg('ai', 'AI', [['', 'All'], ...AIS.map((a) => [a, a])])}</div></div>
      <section class="an-sec"><h2 data-s="costh" aria-live="polite"></h2><div class="an-line" data-s="line"></div><div class="an-chart" data-s="chart"></div><div class="an-legend" data-s="legend"></div><div data-s="table"></div></section>
      <div class="an-split"><section class="an-sec" data-s="which"></section><section class="an-sec" data-s="wrong"></section></div></div>`;
    const q = (s) => el.querySelector(`[data-s="${s}"]`), chart = q('chart');

    function drawChart(focus) {
      width = chart.clientWidth;
      if (!width) return;
      const sc = chart.querySelector('.an-wide'); if (sc) left = sc.scrollLeft;
      const byDay = L().report(state.days, { ai: state.ai || undefined }).byDay;
      const c = chartSvg(byDay, width, phone ? 220 : 180, state.day, phone, !grown);
      grown = true;
      chart.innerHTML = c.html;
      const now = chart.querySelector('.an-wide'); if (now) now.scrollLeft = left ?? now.scrollWidth;
      q('legend').innerHTML = `${(state.ai ? [state.ai] : AIS).map((a) => `<span>${key(a)}${a}</span>`).join('')}<span><i class="an-dash" aria-hidden="true"></i>Average ${usd(c.avg)} a day</span><button class="an-btn" data-table aria-expanded="${state.table}">${state.table ? 'Hide table' : 'Show as table'}</button>`;
      if (focus) { const g = chart.querySelector(`[data-day="${state.day}"]`); g?.focus({ preventScroll: true }); g?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' }); }
    }
    function draw(focus) {
      const ai = state.ai || undefined, all = L().report(state.days, { ai }), r = state.day ? L().report(state.days, { ai, day: state.day }) : all;
      el.querySelectorAll('[data-days]').forEach((b) => b.setAttribute('aria-pressed', +b.dataset.days === state.days));
      el.querySelectorAll('[data-ai]').forEach((b) => b.setAttribute('aria-pressed', b.dataset.ai === state.ai));
      const ab = el.querySelector('[data-aisheet]'); if (ab) ab.textContent = state.ai || 'All AIs';
      q('costh').textContent = costHead(r, state.days, ai, state.day);
      const d = state.day && all.byDay.find((x) => x.day === state.day);
      q('line').innerHTML = d ? `<p>${esc(dayLabel(d))}</p><button class="an-btn" data-all>Show all days</button>` : `<p class="an-sub">${all.tasks ? `${plural(all.tasks, 'task')}. ${phone ? 'Press or drag' : 'Press'} a day to see only that day.` : 'No tasks in this period.'}</p>`;
      q('table').innerHTML = state.table ? tableHtml(all.byDay, ai) : '';
      const rows = r.byAi;
      q('which').innerHTML = `<h2>${esc(adviceHead(rows))}</h2>${compareHtml(rows)}`;
      q('wrong').innerHTML = `<h2>${esc(troubleHead(r))}</h2>${troubleHtml(r, open)}`;
      drawChart(focus);
    }
    const pick = (day, focus) => { if (day === state.day) return; state.day = day; draw(focus); };
    const dayAt = (x) => { const p = chart.querySelector('.an-plot'), g = p.querySelectorAll('.an-day'), b = p.getBoundingClientRect(); return g[Math.max(0, Math.min(g.length - 1, Math.floor(((x - b.left) / b.width) * g.length)))].dataset.day; };

    el.onclick = (e) => {
      if (swallow) { swallow = false; return; }
      const hit = (s) => e.target.closest(s);
      let b;
      if ((b = hit('[data-days]'))) { state.days = +b.dataset.days; state.day = null; left = null; chart.innerHTML = ''; draw(); }
      else if (hit('[data-aisheet]')) { sheet = ctx.sheet({ title: 'Which AI', html: ['', ...AIS].map((a) => `<button data-a="${a}" style="display:block;width:100%;min-height:56px;text-align:left;font-size:16px;color:var(--l1)">${a || 'All AIs'}${a === state.ai ? ', shown now' : ''}</button>`).join(''), onClose: () => { sheet = null; } }); const s = sheet; s.el.onclick = (ev) => { const x = ev.target.closest('[data-a]'); if (!x) return; state.ai = x.dataset.a; s.close(); draw(); }; }
      else if ((b = hit('[data-ai]'))) { state.ai = b.dataset.ai; draw(); }
      else if ((b = hit('[data-day]'))) pick(b.dataset.day);
      else if (hit('[data-all]')) pick(null);
      else if (hit('[data-table]')) { state.table = !state.table; draw(); el.querySelector('[data-table]')?.focus({ preventScroll: true }); }
      else if ((b = hit('[data-why]'))) { const k = b.dataset.why, on = !open.has(k); on ? open.add(k) : open.delete(k); b.setAttribute('aria-expanded', on); b.nextElementSibling.hidden = !on; }
      else if ((b = hit('[data-task]'))) { const t = L().tasks.find((x) => x.id === b.dataset.task); if (t) sheet = ctx.sheet({ title: esc(t.title), html: sheetHtml(t), onClose: () => { sheet = null; } }); }
    };
    el.onkeydown = (e) => {
      const g = e.target.closest?.('[data-day]'); if (!g) return;
      const all = [...chart.querySelectorAll('.an-day')], i = all.indexOf(g);
      const to = { ArrowLeft: i - 1, ArrowRight: i + 1, Home: 0, End: all.length - 1 }[e.key];
      if (to !== undefined) { e.preventDefault(); pick(all[Math.max(0, Math.min(all.length - 1, to))].dataset.day, true); }
      else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); pick(g.dataset.day, true); }
      else if (e.key === 'Escape' && state.day) { e.preventDefault(); pick(null); }
    };
    // Scrubbing: only where the chart does not itself scroll. touch-action pan-y leaves vertical scrolling to the browser.
    el.onpointerdown = (e) => { swallow = false; drag = phone && e.target.closest('.an-plot') && !e.target.closest('.an-wide') ? { x: e.clientX, y: e.clientY, on: false } : null; };
    el.onpointermove = (e) => {
      if (!drag) return;
      const dx = Math.abs(e.clientX - drag.x), dy = Math.abs(e.clientY - drag.y);
      if (!drag.on) { if (Math.max(dx, dy) < 10) return; if (dy >= dx) { drag = null; return; } drag.on = true; try { el.setPointerCapture(e.pointerId); } catch {} }
      pick(dayAt(e.clientX));
    };
    el.onpointerup = () => { if (drag?.on) { swallow = true; setTimeout(() => { swallow = false; }, 0); } drag = null; };
    el.onpointercancel = () => { drag = null; };

    const ro = new ResizeObserver(() => { if (chart.clientWidth !== width) drawChart(); });
    ro.observe(chart);
    const mo = new MutationObserver(() => drawChart());
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
    draw();
    return {
      refresh() { draw(); },
      unmount() { ro.disconnect(); mo.disconnect(); sheet?.close(); el.onclick = el.onkeydown = el.onpointerdown = el.onpointermove = el.onpointerup = el.onpointercancel = null; },
    };
  }
  (window.Screens ??= {}).analysis = { css, mount };
})();
