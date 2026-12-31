// PROTOTYPE. Settings module. Everything lives in memory and survives remounts. Needs chat.js (Chat.esc), fleet.js, logs.js.
(() => {
  const esc = (v) => window.Chat.esc(v);
  const P = { login: true, first: 'home', askStop: true, sounds: false, theme: null, size: 'm', motion: false, chat: true,
    nDone: true, nNeed: true, nFail: true, quiet: false, from: '22:00', to: '07:00', keep: 'forever', wiped: false,
    devices: null, tests: {}, form: null, own: 0 };

  const ICON = {
    general: '<path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="17" r="2"/>',
    look: '<circle cx="12" cy="12" r="8"/><path d="M12 4v16M12 8h6M12 12h8M12 16h6"/>',
    ai: '<path d="M12 4l2 6 6 2-6 2-2 6-2-6-6-2 6-2z"/>',
    modules: '<rect x="4" y="4" width="7" height="7" rx="1.5"/><rect x="13" y="4" width="7" height="7" rx="1.5"/><rect x="4" y="13" width="7" height="7" rx="1.5"/><path d="M16.500 13v7M13 16.500h7"/>',
    devices: '<rect x="3" y="5" width="13" height="10" rx="1.5"/><path d="M2 19h11"/><rect x="16" y="9" width="6" height="11" rx="1.5"/>',
    notify: '<path d="M6 16V11a6 6 0 0112 0v5l2 2H4zM10 21h4"/>',
    data: '<path d="M12 3l8 3v6c0 5-3.500 8-8 9-4.500-1-8-4-8-9V6z"/>',
    keys: '<rect x="3" y="6" width="18" height="12" rx="2"/><path d="M7 10h.01M11 10h.01M15 10h.01M8 14h8"/>',
    about: '<circle cx="12" cy="12" r="8"/><path d="M12 11v5M12 8h.01"/>',
    back: '<path d="M19 12H5M11 6l-6 6 6 6"/>', next: '<path d="M9 6l6 6-6 6"/>', find: '<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.500-4.500"/>',
  };
  const svg = (n) => `<svg class="se-ic" viewBox="0 0 24 24" aria-hidden="true">${ICON[n]}</svg>`;

  const SECTIONS = [['general', 'General'], ['look', 'Appearance'], ['ai', 'AI'], ['modules', 'Modules'], ['devices', 'Devices'], ['notify', 'Notifications'], ['data', 'Data and privacy'], ['keys', 'Shortcuts'], ['about', 'About']];
  const GROUPS = [['ai', 'modules', 'devices'], ['general', 'look', 'notify'], ['data', 'about']];
  const CHOICES = {
    first: { label: 'Open first', opts: [['home', 'Home'], ['last', 'Last chat']] },
    size: { label: 'Text size', opts: [['s', 'Small'], ['m', 'Default'], ['l', 'Large']] },
    keep: { label: 'Keep activity for', opts: [['forever', 'Forever'], ['year', '1 year'], ['days', '90 days']] },
  };
  // [section, row, label, other words] for "Find a setting"
  const INDEX = [['general', 'login', 'Open at login', 'start boot'], ['general', 'first', 'Open first', 'home last chat start'], ['general', 'askStop', 'Ask before stopping a task', 'confirm cancel'], ['general', 'sounds', 'Sound when a task is done', 'audio noise'],
    ['look', 'theme', 'Theme', 'dark light colour night'], ['look', 'size', 'Text size', 'font bigger zoom'], ['look', 'motion', 'Reduce motion', 'animation'], ['look', 'nav', 'Modules: Dock or Rail', 'dock rail bar navigation'],
    ['ai', 'default', 'Default AI', 'claude codex command model'], ['ai', 'ais', 'Models and plan used', 'limit test usage'], ['ai', 'add', 'Add a connection', 'key address api own server'], ['ai', 'access', 'What the AI may do', 'permission full access folder'],
    ['modules', 'chat', 'Chat', 'module'], ['devices', 'list', 'Paired devices', 'remove phone ipad pixel'], ['devices', 'pair', 'Pair a device', 'code phone add'],
    ['notify', 'nDone', 'When a task is done', 'notification'], ['notify', 'nNeed', 'When a task needs you', 'notification'], ['notify', 'nFail', 'When a task fails', 'notification error'], ['notify', 'quiet', 'Quiet hours', 'do not disturb night mute'],
    ['data', 'stored', 'What is stored', 'privacy where size'], ['data', 'keep', 'Keep activity for', 'history retention'], ['data', 'export', 'Export', 'download backup'], ['data', 'wipe', 'Delete all', 'erase clear remove'],
    ['keys', 'keys', 'Keyboard shortcuts', 'keys'], ['about', 'version', 'Version', 'about'], ['about', 'licences', 'Licences', 'license open source fonts']];

  const mount = (el, ctx) => {
    const { f, phone } = ctx, root = document.documentElement;
    if (!P.devices) P.devices = window.Fleet.devices.map(([name, state, kind]) => ({ name, state, kind }));
    let sec = phone ? null : 'general', q = '', lit = null, confirm = null, anim = '', last = '', indexTop = 0, caret = 0, dead = false;
    const timers = new Set(), sheets = new Set();
    const later = (fn, ms) => { const t = setTimeout(() => { timers.delete(t); fn(); }, ms); timers.add(t); };
    const theme = () => P.theme || root.dataset.theme || 'dark';
    const ais = () => f.state.ais;
    const def = () => ais().find((a) => a.isDefault) || ais()[0];
    const full = (a) => (window.Logs?.limits || []).find((l) => l.ai === a.name && l.used >= 100);
    const stateOf = (a) => (full(a) ? `Full until ${full(a).resets.replace(/^at /, '')}` : 'Ready');
    const modelOf = (a) => a.own ? `Your own address, ${a.url}` : window.Logs?.runs.find((r) => r.ai === a.name)?.run.model || { claude: 'Opus 5.6', command: 'DeepSeek V4' }[a.id] || 'Chosen by ' + a.name;
    const sections = () => SECTIONS.filter(([id]) => !phone || id !== 'keys');
    const title = (id) => SECTIONS.find(([s]) => s === id)[1];
    const label = (k, v) => CHOICES[k].opts.find((o) => o[0] === v)[1];
    const others = () => P.devices.filter((d) => d.kind !== 'here').length;
    const summary = (id) => ({
      general: () => `Opens ${P.first === 'home' ? 'Home' : 'the last chat'}${P.login ? ' at login' : ''}`,
      look: () => `${{ dark: 'Dark', light: 'Light', auto: 'Matches device' }[theme()]}, ${label('size', P.size).toLowerCase()} text`,
      ai: () => `${phone ? def().name : ctx.profiles.list[ctx.profiles.def].name} is the default`,
      modules: () => (P.chat ? 'Chat is on' : 'Chat is off'),
      devices: () => (others() ? `${others()} paired with this Mac` : 'Only this Mac'),
      notify: () => { const n = [P.nDone, P.nNeed, P.nFail].filter(Boolean).length; return n ? `${n === 3 ? 'All on' : n + ' of 3 on'}${P.quiet ? ', quiet at night' : ''}` : 'All off'; },
      data: () => (P.wiped ? 'Nothing stored yet' : '48 MB on this Mac'),
      keys: () => 'Hold Option to see keys',
      about: () => 'Version 0.1.0',
    })[id]();

    // ---- building blocks
    const row = (id, name, help, control, cls = '') => `<div class="se-row ${cls} ${lit === id ? 'se-lit' : ''}" data-row="${id}"><div class="se-txt"><span class="se-name" id="se-l-${id}">${name}</span>${help ? `<span class="se-help" id="se-h-${id}">${help}</span>` : ''}</div>${control}</div>`;
    const card = (head, body, note = '') => `<section class="se-group">${head ? `<h2>${head}</h2>` : ''}<div class="se-card">${body}</div>${note ? `<p class="se-note">${note}</p>` : ''}</section>`;
    const knob = '<span class="se-sw" aria-hidden="true"><i></i></span>';
    const sw = (k, name, help) => phone
      ? `<button class="se-row se-tap ${lit === k ? 'se-lit' : ''}" data-row="${k}" data-k="${k}" data-sw="${k}" role="switch" aria-checked="${P[k]}"><span class="se-txt"><span class="se-name">${name}</span>${help ? `<span class="se-help">${help}</span>` : ''}</span>${knob}</button>`
      : row(k, name, help, `<button class="se-swb" data-k="${k}" data-sw="${k}" role="switch" aria-checked="${P[k]}" aria-labelledby="se-l-${k}"${help ? ` aria-describedby="se-h-${k}"` : ''}>${knob}</button>`);
    const radios = (name, opts, value, legend, cls) => `<fieldset class="${cls}"><legend class="se-sr">${legend}</legend>${opts.map(([v, t, sub]) => `<label><input type="radio" name="se-${name}" value="${esc(v)}" data-pick="${name}" data-k="${name}-${esc(v)}" ${v === value ? 'checked' : ''}><span>${esc(t)}${sub ? `<small>${esc(sub)}</small>` : ''}</span></label>`).join('')}</fieldset>`;
    const opener = (k, name, value) => `<button class="se-row se-tap ${lit === k ? 'se-lit' : ''}" data-row="${k}" data-k="${k}" data-choose="${k}" aria-haspopup="dialog"><span class="se-txt"><span class="se-name">${name}</span><span class="se-help">${esc(value)}</span></span>${svg('next')}</button>`;
    const choice = (k, help) => phone ? opener(k, CHOICES[k].label, label(k, P[k])) : row(k, CHOICES[k].label, help, radios(k, CHOICES[k].opts, P[k], CHOICES[k].label, 'se-seg'));
    const btn = (act, text, cls = '', extra = '') => `<button class="se-btn ${cls}" data-act="${act}" data-k="${act}" ${extra}>${text}</button>`;
    const fact = (name, value) => `<div class="se-row"><div class="se-txt"><span class="se-name">${name}</span></div><span class="se-val">${value}</span></div>`;

    const preview = (kind) => { const win = (g, p, t) => `<span class="se-win" style="background:${g}"><span style="background:${p}"><i style="background:${t};width:70%"></i><i style="background:${t};width:45%"></i></span><span><i style="background:${t};width:80%"></i><i style="background:${t};width:60%"></i><b></b></span></span>`;
      const d = win('#15110f', '#2a211c', '#dccfbf'), l = win('#f1ede7', '#fffdf9', '#443830');
      return `<span class="se-pv se-pv-${kind}">${kind === 'dark' ? d : kind === 'light' ? l : d + l}</span>`; };

    const aiBlock = (a) => {
      const limits = (window.Logs?.limits || []).filter((l) => l.ai === a.name), t = P.tests[a.id];
      const used = limits.filter((l) => l.used != null).map((l) => `<div class="se-meter"><span>${esc(l.name)} limit</span><span class="se-bar" role="progressbar" aria-label="${esc(a.name)} ${esc(l.name)} limit used" aria-valuenow="${l.used}" aria-valuemin="0" aria-valuemax="100"><i style="width:${l.used}%;background:var(--${a.id},var(--lamp))"></i></span><span>${l.used}% used</span></div>`).join('');
      return `<div class="se-ai"><div class="se-aihead"><i class="se-dot" style="background:var(--${a.id},var(--l3))"></i><h3>${esc(a.name)}</h3><span class="se-state ${full(a) ? 'se-full' : ''}">${stateOf(a)}</span></div>
        <p class="se-help">${esc(modelOf(a))}</p>${used || '<p class="se-help">Does not say how much of the plan is used</p>'}
        <div class="se-actions">${a.isDefault ? '<span class="se-isdef">Default</span>' : btn('def:' + a.id, 'Make default', '', `aria-label="Make ${esc(a.name)} the default"`)}
        ${btn('test:' + a.id, t === 'busy' ? 'Testing' : 'Test', '', `aria-label="Test ${esc(a.name)}" ${t === 'busy' ? 'aria-disabled="true"' : ''}`)}
        <span class="se-ok" role="status">${t === 'ok' ? (full(a) ? 'Works, but the limit is full' : 'Works') : ''}</span></div></div>`;
    };
    const form = () => {
      const F = P.form, field = (k, name, type, hint) => `<label class="se-field"><span>${name}</span><input type="${type}" data-form="${k}" data-k="f-${k}" value="${esc(F[k])}" placeholder="${hint}" autocomplete="off" spellcheck="false" ${F.err[k] ? `aria-invalid="true" aria-describedby="se-e-${k}"` : ''}>${F.err[k] ? `<em id="se-e-${k}">${F.err[k]}</em>` : ''}</label>`;
      return `<form class="se-form" novalidate>${field('name', 'Name', 'text', 'My server')}${field('url', 'Address', 'url', 'https://example.com/v1')}${field('key', 'Key', 'password', 'Paste the key')}<p class="se-help">The key stays on this Mac.</p><div class="se-actions"><button type="submit" class="se-btn se-main" data-k="f-save">Add connection</button>${btn('form-cancel', 'Cancel')}</div></form>`;
    };

    // Mac: profiles grouped under their AI.
    const profiles = () => {
      const R = ctx.profiles, F = P.pform;
      const one = (p) => { const i = R.list.indexOf(p); return `<div class="se-row" data-prof="${i}"><div class="se-txt"><span class="se-name">${esc(p.name)}</span><span class="se-help">${esc(p.account)}<span class="se-ok" role="status">${P.tests['p:' + p.name] === 'ok' ? ' · Works, 1.2 s' : ''}</span></span></div>${radios('model' + i, p.models.map((m) => [m, m]), p.model, `Default model for ${esc(p.name)}`, 'se-seg se-wrap')}${phone ? '' : btn('ptest:' + i, P.tests['p:' + p.name] === 'busy' ? 'Testing' : 'Test', '', `aria-label="Test ${esc(p.name)}" ${P.tests['p:' + p.name] === 'busy' ? 'aria-disabled="true"' : ''}`)}<span class="se-mk">${R.def === i ? '<span class="se-isdef">Default</span>' : btn('prof:' + i, 'Make default', '', `aria-label="Make ${esc(p.name)} the default"`)}</span></div>`; };
      const field = (k, name, hint) => `<label class="se-field"><span>${name}</span><input data-pform="${k}" data-k="p-${k}" value="${esc(F[k])}" placeholder="${hint}" autocomplete="off" spellcheck="false">${F.err[k] ? `<em>${F.err[k]}</em>` : ''}</label>`;
      return `<div data-row="default" class="${lit === 'default' || lit === 'ais' ? 'se-lit' : ''}">${['Claude', 'Codex', 'Command Code'].map((ai) => card(ai, R.list.filter((p) => p.ai === ai).map(one).join(''))).join('')}</div>`
        + (!phone && ais().some((a) => a.own) ? card('Your own addresses', ais().filter((a) => a.own).map((a) => `<div class="se-row"><div class="se-txt"><span class="se-name">${esc(a.name)}</span><span class="se-help">${esc(a.url)}<span class="se-ok" role="status">${P.tests[a.id] === 'ok' ? ' · Works, 1.2 s' : ''}</span></span></div>${btn('test:' + a.id, P.tests[a.id] === 'busy' ? 'Testing' : 'Test', '', `aria-label="Test ${esc(a.name)}"`)}</div>`).join('')) : '')
        + `<section class="se-group ${lit === 'add' ? 'se-lit' : ''}" data-row="add">${!phone && P.form ? `<h2>Your own address</h2>${form()}` : F ? `<h2>New profile</h2><form class="se-form" novalidate>${radios('pai', ['Claude', 'Codex', 'Command Code'].map((a) => [a, a]), F.ai, 'AI', 'se-seg se-wrap')}${field('name', 'Name', 'Claude school')}${field('account', 'Account', 'you@example.com')}<div class="se-actions"><button type="submit" class="se-btn se-main" data-k="p-save">Add profile</button>${btn('pform-cancel', 'Cancel')}</div></form>` : `<div class="se-actions">${btn('pform-open', 'Add a profile')}${phone ? '' : btn('form-open', 'Add your own address')}</div>`}</section>`;
    };
    // Phone: one row per profile; its choices live in a sheet.
    const phoneProfiles = () => {
      const R = ctx.profiles;
      const rows = R.list.map((p, i) => `<button class="se-row se-tap" data-row="p${i}" data-k="p${i}" data-act="profile:${i}" aria-haspopup="dialog"><span class="se-txt"><span class="se-name">${esc(p.name)}</span><span class="se-help se-one">${esc(p.account)}, ${esc(p.model)}</span></span>${R.def === i ? '<span class="se-isdef">Default</span>' : ''}</button>`).join('');
      const add = (act, text) => `<button class="se-row se-tap" data-k="${act}" data-act="${act}"><span class="se-name">${text}</span></button>`;
      return `<section class="se-group" data-row="default">${rows}${P.pform || P.form ? '' : add('pform-open', 'Add a profile') + add('form-open', 'Add your own address')}</section>`
        + (P.pform ? `<section class="se-group" data-row="add"><h2>New profile</h2><form class="se-form" novalidate>${radios('pai', ['Claude', 'Codex', 'Command Code'].map((a) => [a, a]), P.pform.ai, 'AI', 'se-seg se-wrap')}${['name', 'account'].map((k) => `<label class="se-field"><span>${k === 'name' ? 'Name' : 'Account'}</span><input data-pform="${k}" data-k="p-${k}" value="${esc(P.pform[k])}" autocomplete="off">${P.pform.err[k] ? `<em>${P.pform.err[k]}</em>` : ''}</label>`).join('')}<div class="se-actions"><button type="submit" class="se-btn se-main" data-k="p-save">Add profile</button>${btn('pform-cancel', 'Cancel')}</div></form></section>` : '')
        + (P.form ? `<section class="se-group" data-row="add"><h2>Your own address</h2>${form()}</section>` : '');
    };
    const profileSheet = (i) => {
      const R = ctx.profiles, p = R.list[i], only = R.list.filter((x) => x.ai === p.ai).length < 2;
      const b = (a, text, cls, off) => `<button class="se-btn se-wide ${cls}" data-a="${a}" ${off ? 'disabled' : ''}>${text}</button>`;
      let s; s = sheet({ title: p.name, html: `<div class="se-sheet se-prof">${radios('pm', p.models.map((m) => [m, m]), p.model, `Model for ${esc(p.name)}`, 'se-radios')}${b('def', R.def === i ? 'This is the default' : 'Make default', '', R.def === i)}${b('test', 'Test', '')}${b('remove', 'Remove', 'se-danger', R.def === i || only)}</div>`,
        onMount: (node) => node.querySelector('.se-sheet').addEventListener('click', (e) => {
          const m = e.target.closest('input[data-pick]'), a = e.target.closest('[data-a]')?.dataset.a;
          if (m) { p.model = m.value; render(); }
          else if (a === 'def') { ctx.setProfile(i); s.close(); render(); }
          else if (a === 'test') { const t = e.target.closest('button'); t.textContent = 'Testing'; later(() => { t.textContent = 'Works'; }, 1200); }
          else if (a === 'remove') { s.close(); const undo = ctx.removeProfile(i); render(); ctx.toast(`${p.name} removed`, () => { undo(); render(); }); }
        }) });
    };
    const access = (cls = '') => `<section class="se-group ${cls} ${lit === 'access' ? 'se-lit' : ''}" data-row="access"><h2>What the AI may do</h2><div class="se-card"><div class="se-row"><div class="se-txt"><span class="se-name">Full access: it can change files and run commands on this Mac</span><span class="se-help">It starts in the work folder <code>~/Lemnos</code></span></div></div></div></section>`;

    const BODY = {
      general: () => card('Starting up', sw('login', 'Open at login', 'Lemnos starts when this Mac does') + choice('first', 'What you see when Lemnos opens'))
        + card('While working', sw('askStop', 'Ask before stopping a task', 'So a task is not stopped by mistake') + sw('sounds', 'Sound when a task is done', 'A short, quiet chime')),
      look: () => `<section class="se-group"><h2>Theme</h2><div data-row="theme" class="${lit === 'theme' ? 'se-lit' : ''}"><fieldset class="se-themes"><legend class="se-sr">Theme</legend>${[['dark', 'Dark'], ['light', 'Light'], ['auto', 'Match the device']].map(([v, t]) => `<label>${preview(v)}<span><input type="radio" name="se-theme" value="${v}" data-pick="theme" data-k="theme-${v}" ${theme() === v ? 'checked' : ''}> ${t}</span></label>`).join('')}</fieldset></div></section>`
        + (phone ? '' : card('', row('nav', 'Modules: Dock or Rail', 'Where Home, Chat and the rest sit', radios('nav', [['dock', 'Dock'], ['rail', 'Rail']], ctx.navMode, 'Modules', 'se-seg'))))
        + card('Reading', choice('size', 'For messages and answers') + `<p class="se-sample se-size-${P.size}">The lamp is lit. Your notes are ready to read.</p>` + sw('motion', 'Reduce motion', 'Things appear without sliding')),
      ai: () => phone && ctx.profiles ? phoneProfiles() + access() : ctx.profiles ? profiles() + access('se-narrow') : card('', phone ? opener('default', 'Default AI', def().name) : row('default', 'Default AI', 'Used for new chats unless you name another', radios('default', ais().map((a) => [a.id, a.name]), def().id, 'Default AI', 'se-seg se-wrap')))
        + `<section class="se-group"><h2>Connections</h2><div class="se-card ${lit === 'ais' ? 'se-lit' : ''}" data-row="ais">${ais().map(aiBlock).join('')}</div></section>`
        + `<section class="se-group ${lit === 'add' ? 'se-lit' : ''}" data-row="add">${P.form ? `<h2>New connection</h2><div class="se-card">${form()}</div>` : btn('form-open', 'Add a connection', 'se-wide')}</section>`
        + access(),
      modules: () => card('', sw('chat', 'Chat', 'Ask an AI to do things on this Mac'), 'More will come here.'),
      devices: () => card('Your devices', `<div data-row="list" class="${lit === 'list' ? 'se-lit' : ''}">${P.devices.map((d, i) => {
        const here = d.kind === 'here';
        if (confirm === d.name) return `<div class="se-row se-confirm" role="group" aria-label="Remove ${esc(d.name)}"><div class="se-txt"><span class="se-name">Remove ${esc(d.name)}?</span><span class="se-help">It will need a new code to connect again</span></div><div class="se-actions">${btn('keep:' + i, 'Cancel')}${btn('gone:' + i, 'Remove', 'se-danger')}</div></div>`;
        return `<div class="se-row" ${here ? '' : `data-dev="${i}"`}><div class="se-txt"><span class="se-name">${here ? 'This Mac' : esc(d.name)}</span><span class="se-help">${here ? `${esc(d.name)}, does the work` : esc(d.state)}</span></div>${here ? '' : btn('ask:' + i, 'Remove', '', `aria-label="Remove ${esc(d.name)}"`)}</div>`; }).join('')}</div>`)
        + `<section class="se-group ${lit === 'pair' ? 'se-lit' : ''}" data-row="pair">${btn('pair', 'Pair a device', phone ? 'se-main se-wide' : 'se-main')}<p class="se-note">A paired device can give tasks to this Mac.</p></section>`,
      notify: () => card('Tell me', sw('nDone', 'When a task is done') + sw('nNeed', 'When a task needs you', 'It has a question or cannot go on') + sw('nFail', 'When a task fails'))
        + card('Quiet hours', sw('quiet', 'Quiet hours', 'No sounds or notices in this time') + (P.quiet ? ['from', 'to'].map((k) => row(k, k === 'from' ? 'From' : 'Until', '', `<input class="se-time" type="time" data-time="${k}" data-k="t-${k}" value="${P[k]}" aria-labelledby="se-l-${k}">`)).join('') : '')),
      data: () => `<section class="se-group ${lit === 'stored' ? 'se-lit' : ''}" data-row="stored"><h2>What is stored</h2><div class="se-card">${fact('Chats, steps and changed files', P.wiped ? 'Nothing' : '45 MB')}${fact('Activity history', P.wiped ? 'Nothing' : '3 MB')}${fact('Settings and keys', 'Under 1 MB')}</div><p class="se-note">All of it is kept on this Mac, in <code>~/Library/Application Support/Lemnos</code>. What you ask an AI, and the files it reads, are sent to that AI's service.</p></section>`
        + card('History', choice('keep', 'Older activity is removed'))
        + card('Your data', `<div class="se-row ${lit === 'export' ? 'se-lit' : ''}" data-row="export"><div class="se-txt"><span class="se-name">Export</span><span class="se-help">One file with your chats and activity</span></div>${btn('export', 'Export')}</div><div class="se-row ${lit === 'wipe' ? 'se-lit' : ''}" data-row="wipe"><div class="se-txt"><span class="se-name">Delete all</span><span class="se-help">Chats and activity. Your files are not touched</span></div>${btn('wipe', 'Delete all', 'se-danger')}</div>`),
      keys: () => [['Go to', [['Home', '⌘ 1'], ['Chat', '⌘ 2'], ['Activity', '⌘ 3'], ['Analysis', '⌘ 4'], ['Settings', '⌘ 5']]], ['Tasks', [['New chat', 'T'], ['Stop this task', '.'], ['Next chat', 'J'], ['Previous chat', 'K']]], ['Anywhere', [['Search and commands', '⌘ K'], ['Write a message', '/'], ['Light or dark', 'D'], ['Help', '?'], ['Close', 'Esc']]]]
        .map(([h, list]) => card(h, list.map(([n, k]) => `<div class="se-row se-slim"><span class="se-txt">${n}</span><kbd>${k}</kbd></div>`).join(''))).join('') + '<p class="se-note">While typing, hold Option with the key.</p>',
      about: () => `<div data-row="version" class="${lit === 'version' ? 'se-lit' : ''}">${card('Lemnos', fact('Version', '0.1.0'))}</div><div data-row="licences" class="${lit === 'licences' ? 'se-lit' : ''}">${card('Licences', fact('Hanken Grotesk', 'SIL Open Font Licence 1.1') + fact('JetBrains Mono', 'SIL Open Font Licence 1.1'))}</div>`,
    };

    const results = () => {
      const w = q.trim().toLowerCase(); if (!w) return '';
      const hit = INDEX.filter(([s, , n, more]) => (!phone || s !== 'keys') && !(phone && r === 'nav') && `${phone ? n : n.replace(/^Models and plan used$/, 'Profiles and models').replace(/^Add a connection$/, 'Add a profile')} ${more} ${title(s)}`.toLowerCase().includes(w)).slice(0, 7);
      return hit.length ? hit.map(([s, r, n]) => `<button data-hit="${s}:${r}" data-k="hit-${r}"><span>${phone ? n : n.replace(/^Models and plan used$/, 'Profiles and models').replace(/^Add a connection$/, 'Add a profile').replace(/^Default AI$/, 'Default profile')}</span><small>${title(s)}</small></button>`).join('') : '<p>No setting matches that</p>';
    };
    const search = () => `<div class="se-find"><label>${svg('find')}<span class="se-sr">Find a setting</span><input type="search" data-k="find" data-find placeholder="Find a setting" value="${esc(q)}" autocomplete="off"></label><div class="se-hits" aria-live="polite">${results()}</div></div>`;
    const navItem = ([id, name]) => `<button class="se-nav" data-go="${id}" data-k="go-${id}" ${!phone && sec === id ? 'aria-current="page"' : ''}>${svg(id)}<span><b>${name}</b><small>${esc(summary(id))}</small></span></button>`;

    // Mac, wide: a quiet preview or explanation beside the section, only where it helps.
    const ASIDE = {
      look: () => `<h2>Preview</h2><div class="se-mini ${ctx.navMode === 'rail' ? 'se-mini-rail' : ''} se-mini-${P.size}" aria-hidden="true"><nav><i class="on"></i><i></i><i></i><i></i><i></i></nav><div><b></b><em></em><i></i><i></i><i></i><i></i></div></div><p class="se-note">${label('size', P.size)} text, ${ctx.navMode === 'rail' ? 'rail on the left' : 'dock at the bottom'}.</p>`,
      ai: () => access(),
      devices: () => '<h2>How pairing works</h2><ol class="se-steps"><li>Open Lemnos on the other device.</li><li>Choose Pair with a Mac.</li><li>Scan the code, or type the digits.</li></ol>',
    };
    const view = () => {
      if (!phone) return `<div class="se se-mac"><header><h1>Settings</h1><h2 class="se-title">${title(sec)}</h2>${search()}</header><div class="se-cols"><nav aria-label="Settings sections"><i class="se-caret" style="transform:translateY(${caret * 64}px)"></i>${sections().map(navItem).join('')}</nav><main><p class="se-lead">${esc(summary(sec))}</p>${BODY[sec]()}</main>${ASIDE[sec] ? `<aside class="se-aside">${ASIDE[sec]()}</aside>` : ''}</div></div>`;
      if (!sec) return `<div class="se se-phone ${anim}"><h1 class="se-big">Settings</h1>${search()}${GROUPS.map((g) => `<div class="se-card se-index">${g.map((id) => navItem(SECTIONS.find((s) => s[0] === id))).join('')}</div>`).join('')}</div>`;
      return `<div class="se se-phone ${anim}"><header class="se-head"><button class="se-back" data-act="back" data-k="back" aria-label="Back to Settings">${svg('back')}</button><h1>${title(sec)}</h1></header><p class="se-lead">${esc(summary(sec))}</p>${BODY[sec]()}</div>`;
    };

    const focusKey = (k) => k && el.querySelector(`[data-k="${CSS.escape(k)}"]`)?.focus({ preventScroll: true });
    const render = (focus) => {
      if (dead) return;
      const html = view();
      if (html !== last || anim) {
        const a = document.activeElement, keep = focus || (el.contains(a) ? a.dataset.k : null), top = el.scrollTop;
        el.innerHTML = last = html; el.scrollTop = top; focusKey(keep); anim = '';
        last = view(); // without the slide class, so an idle refresh leaves the page alone
      } else if (focus) focusKey(focus);
      const c = el.querySelector('.se-caret'), i = sections().findIndex(([id]) => id === sec);
      if (c && i !== caret) { caret = i; last = view(); c.getBoundingClientRect(); c.style.transform = `translateY(${i * 64}px)`; }
    };

    const open = (id, row) => {
      const from = sec; if (phone && !from) indexTop = el.scrollTop;
      sec = id; confirm = null; q = ''; lit = row || null; if (phone && from !== id) anim = id ? 'se-in' : 'se-out';
      render(phone ? (id ? 'back' : 'go-' + from) : 'go-' + id);
      el.scrollTop = phone && !id ? indexTop : 0;
      if (row) { const t = el.querySelector(`[data-row="${row}"]`); t?.scrollIntoView({ block: 'center' }); t?.matches('[data-k]') ? t.focus({ preventScroll: true }) : t?.querySelector('input,button')?.focus({ preventScroll: true }); later(() => { lit = null; el.querySelectorAll('.se-lit').forEach((x) => x.classList.remove('se-lit')); last = view(); }, 1800); }
    };

    const sheet = (opts) => { let s; const close = opts.onClose; s = ctx.sheet({ ...opts, onClose: () => { sheets.delete(s); close?.(); } }); sheets.add(s); return s; };
    const setValue = (name, v) => {
      if (name === 'default') return f.setDefault(v);
      if (name === 'theme') { P.theme = v; return ctx.setTheme(v); }
      if (name === 'nav') return ctx.setNav(v);
      if (name === 'pai') { P.pform.ai = v; return; }
      if (name.startsWith('model')) { ctx.profiles.list[+name.slice(5)].model = v; return; }
      P[name] = v; if (name === 'size') root.dataset.textSize = v;
    };
    const chooseSheet = (k) => {
      const c = k === 'default' ? { label: 'Default AI', opts: ais().map((a) => [a.id, a.name, stateOf(a)]) } : CHOICES[k];
      let s; s = sheet({ title: c.label, html: `<div class="se-sheet">${radios(k, c.opts, k === 'default' ? def().id : P[k], c.label, 'se-radios')}</div>`,
        onMount: (node) => node.querySelector('.se-sheet').addEventListener('click', (e) => { const i = e.target.closest('input[data-pick]'); if (!i) return; setValue(k, i.value); s?.close(); render(k); }) });
    };
    const pairSheet = () => {
      let timer = 0, seed = 7, left = 300;
      const code = () => { let s = seed; const rnd = () => (s = (s * 16807) % 2147483647) / 2147483647, finder = [[0, 0], [14, 0], [0, 14]];
        let out = ''; for (let y = 0; y < 21; y++) for (let x = 0; x < 21; x++) if (!finder.some(([a, b]) => x >= a - 1 && x <= a + 7 && y >= b - 1 && y <= b + 7) && rnd() > 0.52) out += `M${x} ${y}h1v1h-1z`;
        finder.forEach(([a, b]) => (out += `M${a} ${b}h7v7h-7zM${a + 1} ${b + 1}v5h5v-5zM${a + 2} ${b + 2}h3v3h-3z`));
        return `<svg viewBox="-2 -2 25 25" role="img" aria-label="Square code for pairing"><rect x="-2" y="-2" width="25" height="25" fill="#fffdf9"/><path d="${out}" fill="#1f1510" fill-rule="evenodd"/></svg>`; };
      const digits = () => (seed === 7 ? '4821 0937' : String((seed * 7919) % 10000).padStart(4, '0') + ' ' + String((seed * 3571) % 10000).padStart(4, '0'));
      const time = () => (left ? `Works for ${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}` : 'This code has ended. Get a new one.');
      sheet({ title: 'Pair a device', onClose: () => clearInterval(timer),
        html: `<div class="se-sheet se-pair"><ol><li>Open Lemnos on the other device.</li><li>Choose Pair with a Mac.</li><li>Scan this code, or type the digits.</li></ol><div class="se-qr">${code()}</div><p class="se-digits">${digits()}</p><p class="se-left">${time()}</p><button class="se-btn se-wide">New code</button></div>`,
        onMount: (node) => { const box = node.querySelector('.se-sheet'), put = (c, v) => { box.querySelector(c).textContent = v; };
          box.querySelector('button').addEventListener('click', () => { seed += 1; left = 300; box.querySelector('.se-qr').innerHTML = code(); put('.se-digits', digits()); put('.se-left', time()); });
          timer = setInterval(() => { if (!box.isConnected) return clearInterval(timer); if (left) { left -= 1; put('.se-left', time()); } }, 1000); } });
    };
    const wipeSheet = () => {
      let s; s = sheet({ title: 'Delete all', html: '<form class="se-sheet se-form"><p>This deletes every chat and all activity on this Mac. It cannot be undone. Your files are not touched.</p><label class="se-field"><span>Type "delete" to confirm</span><input type="text" autocomplete="off" autocapitalize="off" spellcheck="false"></label><button type="submit" class="se-btn se-danger se-wide" disabled>Delete all</button></form>',
        onMount: (node) => { const form = node.querySelector('.se-sheet'), input = form.querySelector('input'), go = form.querySelector('button'), ok = () => input.value.trim().toLowerCase() === 'delete';
          input.addEventListener('input', () => { go.disabled = !ok(); });
          form.addEventListener('submit', (e) => { e.preventDefault(); if (!ok()) return; P.wiped = true; s?.close(); render('wipe'); ctx.toast('All chats and activity deleted'); }); } });
    };

    const act = (name, id) => {
      if (name === 'back') return open(null);
      if (name === 'profile') return profileSheet(+id);
      if (name === 'def') { f.setDefault(id); return render('test:' + id); }
      if (name === 'test') { if (P.tests[id] === 'busy') return; P.tests[id] = 'busy'; render(); return setTimeout(() => { P.tests[id] = 'ok'; render(); }, 1200); }
      if (name === 'prof') { ctx.setProfile(+id); return render('model' + id + '-' + ctx.profiles.list[+id].model); }
      if (name === 'ptest') { const k = 'p:' + ctx.profiles.list[id].name; if (P.tests[k] === 'busy') return; P.tests[k] = 'busy'; render(); return later(() => { P.tests[k] = 'ok'; render(); }, 1200); }
      if (name === 'pform-open') { if (!phone) P.form = null; P.pform = { ai: 'Claude', name: '', account: '', err: {} }; return render('p-name'); }
      if (name === 'pform-cancel') { P.pform = null; return render('pform-open'); }
      if (name === 'form-open') { if (!phone) P.pform = null; P.form = { name: '', url: '', key: '', err: {} }; return render('f-name'); }
      if (name === 'form-cancel') { P.form = null; return render('form-open'); }
      if (name === 'ask') { confirm = P.devices[id].name; return render('keep:' + id); }
      if (name === 'keep') { confirm = null; return render('ask:' + id); }
      if (name === 'gone') { const i = +id, [d] = P.devices.splice(i, 1); confirm = null; render('pair');
        return ctx.toast(`${d.name} removed`, () => { P.devices.splice(i, 0, d); render(); }); }
      if (name === 'pair') return pairSheet();
      if (name === 'export') return ctx.toast('Exported to your Downloads folder');
      if (name === 'wipe') return wipeSheet();
    };

    // Right click on a profile or a device (Mac).
    const rename = (title, old, taken, done) => {
      let s; s = sheet({ title, html: `<form class="se-sheet se-form" novalidate><label class="se-field"><span>Name</span><input type="text" value="${esc(old)}" autocomplete="off" spellcheck="false"><em hidden></em></label><button type="submit" class="se-btn se-main se-wide">Save</button></form>`,
        onMount: (node) => { const form = node.querySelector('form'), input = form.querySelector('input'), err = form.querySelector('em'); input.focus(); input.select();
          form.addEventListener('submit', (e) => { e.preventDefault(); const name = input.value.trim(), why = !name ? 'Give it a name.' : name !== old && taken(name) ? 'That name is already used.' : ''; if (why) { err.textContent = why; err.hidden = false; return; } done(name); s?.close(); render(); }); } });
    };
    const same = (a, b) => a.toLowerCase() === b.toLowerCase();
    const menu = (t) => {
      const row = t.closest('[data-prof],[data-dev]'); if (!row) return null;
      if (row.dataset.prof != null) {
        const R = ctx.profiles, i = +row.dataset.prof, p = R.list[i];
        return [{ label: 'Make default', off: R.def === i, run: () => { ctx.setProfile(i); render(); } },
          { label: 'Rename', run: () => rename('Rename profile', p.name, (n) => R.list.some((x) => x !== p && same(x.name, n)), (n) => { p.name = n; }) }, '-',
          { label: 'Remove', danger: true, off: R.def === i || R.list.filter((x) => x.ai === p.ai).length < 2, run: () => { const undo = ctx.removeProfile(i); render(); ctx.toast(`${p.name} removed`, () => { undo(); render(); }); } }];
      }
      const i = +row.dataset.dev, d = P.devices[i];
      return [{ label: 'Rename', run: () => rename('Rename device', d.name, (n) => P.devices.some((x) => x !== d && same(x.name, n)), (n) => { d.name = n; }) }, '-', { label: 'Remove', danger: true, run: () => act('gone', i) }];
    };

    const onClick = (e) => {
      const t = e.target.closest('[data-go],[data-hit],[data-sw],[data-choose],[data-act]'); if (!t || !el.contains(t)) return;
      const d = t.dataset;
      if (d.go) return open(d.go);
      if (d.hit) return open(...d.hit.split(':'));
      if (d.sw) { P[d.sw] = !P[d.sw]; if (d.sw === 'motion') root.dataset.motion = P.motion ? 'reduce' : ''; return render(d.sw); }
      if (d.choose) return chooseSheet(d.choose);
      const [name, id] = d.act.split(':');
      act(name, id);
    };
    const onChange = (e) => { const d = e.target.dataset; if (d.pick) { setValue(d.pick, e.target.value); render(d.k); } else if (d.time) { P[d.time] = e.target.value; } };
    const onInput = (e) => {
      const d = e.target.dataset;
      if (d.pform) { P.pform[d.pform] = e.target.value; last = view(); }
      else if (d.form) { P.form[d.form] = e.target.value; last = view(); }
      else if (e.target.matches('[data-find]')) { q = e.target.value; el.querySelector('.se-hits').innerHTML = results(); last = view(); }
    };
    const onSubmit = (e) => {
      e.preventDefault();
      if (P.pform) {
        const N = P.pform, R = ctx.profiles, name = N.name.trim(); N.err = {};
        if (!name) N.err.name = 'Give it a name.'; else if (R.list.some((p) => p.name.toLowerCase() === name.toLowerCase())) N.err.name = 'That name is already used.';
        if (!N.account.trim()) N.err.account = 'Say which account it uses.';
        const bad = Object.keys(N.err)[0]; if (bad) return render('p-' + bad);
        const models = R.list.find((p) => p.ai === N.ai).models;
        R.list.push({ name, ai: N.ai, account: N.account.trim(), models, model: models[0] }); P.pform = null; render('pform-open'); return ctx.toast(`${name} added`);
      }
      const F = P.form; if (!F) return;
      F.err = {};
      if (!F.name.trim()) F.err.name = 'Give it a name.'; else if (ais().some((a) => a.name.toLowerCase() === F.name.trim().toLowerCase())) F.err.name = 'That name is already used.';
      if (!/^https?:\/\/[^\s/]+/i.test(F.url.trim())) F.err.url = 'Start with https:// or http://';
      if (!F.key.trim()) F.err.key = 'Paste the key.';
      const bad = Object.keys(F.err)[0]; if (bad) return render('f-' + bad);
      const id = 'own' + ++P.own, name = F.name.trim();
      ais().push({ id, name, url: F.url.trim(), own: true, line: 'Your own address', isDefault: false }); P.form = null;
      render('test:' + id); ctx.toast(`${name} added`);
    };
    const onKey = (e) => {
      if (e.target.matches('[data-find]')) {
        if (e.key === 'Enter') { e.preventDefault(); el.querySelector('[data-hit]')?.click(); }
        if (e.key === 'Escape' && q) { e.stopPropagation(); q = ''; e.target.value = ''; el.querySelector('.se-hits').innerHTML = ''; last = view(); }
      } else if (e.key === 'Escape' && (confirm || (phone && sec))) { e.stopPropagation(); if (confirm) { confirm = null; render(); } else open(null); }
    };
    const events = [['click', onClick], ['change', onChange], ['input', onInput], ['submit', onSubmit], ['keydown', onKey]];
    events.forEach(([n, fn]) => el.addEventListener(n, fn));
    render();
    return {
      refresh: () => render(), menu,
      unmount() { dead = true; timers.forEach(clearTimeout); [...sheets].forEach((s) => s?.close()); events.forEach(([n, fn]) => el.removeEventListener(n, fn)); el.innerHTML = ''; },
    };
  };

  const css = `
.se{color:var(--l2);padding:32px 32px 64px}.se h1{font-size:28px;line-height:1.2;color:var(--l1)}.se h2{font-size:17px;font-weight:600;color:var(--l1);margin:0 0 8px}.se h3{font-size:16px;font-weight:600;color:var(--l1)}
.se-ic{width:20px;height:20px;flex:none;fill:none;stroke:currentColor;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
.se-sr{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)}
.se fieldset,.se-sheet fieldset{border:0;padding:0}
.se-mac{max-width:908px;margin:0 auto}.se-mac header{display:flex;justify-content:space-between;align-items:center;gap:24px;margin-bottom:24px}.se-mac .se-find{width:320px;position:relative}
.se-mac .se-hits{position:absolute;z-index:5;top:48px;left:0;right:0}.se-hits:empty{display:none}
.se-find label{display:flex;align-items:center;gap:8px;background:var(--plane);border-radius:var(--r2);padding:0 12px;height:40px;color:var(--l3)}.se-find label:focus-within{outline:2px solid var(--lamp)}.se-find input{flex:1;color:var(--l1)}.se-find input:focus-visible{outline:0}
.se-hits{background:var(--raised);border-radius:var(--r2);box-shadow:var(--shadow);padding:4px}.se-hits button{display:flex;justify-content:space-between;gap:12px;width:100%;padding:8px 12px;border-radius:var(--r1);color:var(--l1)}.se-hits small{font-size:13px;color:var(--l3)}.se-hits button:focus-visible{background:var(--lamp-soft)}.se-hits p{padding:8px 12px;color:var(--l3)}
.se-cols{display:grid;grid-template-columns:220px minmax(0,620px);gap:32px;align-items:start}
.se-mac nav{position:sticky;top:16px}.se-nav{display:flex;align-items:center;gap:12px;width:100%;height:56px;padding:0 12px;border-radius:var(--r2);color:var(--l3);position:relative}.se-nav span{display:flex;flex-direction:column;flex:1}.se-nav b{font-weight:600;color:var(--l1);font-size:15px;line-height:1.35}.se-nav small{font-size:12.500px;color:var(--l3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.se-mac .se-nav:hover{background:var(--plane)}.se-mac .se-nav[aria-current]{background:var(--lit);color:var(--lamp)}
.se-caret{position:absolute;left:0;top:14px;width:3px;height:28px;border-radius:2px;background:var(--lamp);z-index:1;transition:transform var(--glide)}
.se-title{font-size:22px!important;margin:0!important}.se-lead{color:var(--l3);font-size:14px;margin:0 0 24px}
.se-group{margin-bottom:24px;border-radius:var(--r3)}.se-card{background:var(--plane);border-radius:var(--r3);padding:4px}.se-note{font-size:13.500px;color:var(--l3);padding:8px 16px 0}.se-note code{overflow-wrap:anywhere}
.se-row{display:flex;flex-wrap:wrap;align-items:center;gap:8px 16px;width:100%;min-height:64px;padding:12px 16px;border-radius:var(--r2)}.se-txt{display:flex;flex-direction:column;flex:1 1 200px}.se-name{color:var(--l1);font-weight:500}.se-help{display:block;font-size:13.500px;color:var(--l3)}.se-val{color:var(--l3);font-size:14px}.se-slim{min-height:44px;padding-block:8px}
.se-lit{background:var(--lamp-soft);box-shadow:0 0 0 2px var(--lamp)}.se-row,.se-card{transition:background-color var(--fade)}
.se-swb{padding:8px 0}.se-sw{display:block;flex:none;width:44px;height:26px;border-radius:13px;background:var(--l4);padding:3px;transition:background-color var(--glide)}.se-sw i{display:block;width:20px;height:20px;border-radius:50%;background:var(--ground);transition:transform var(--glide)}[aria-checked=true] .se-sw{background:var(--lamp)}[aria-checked=true] .se-sw i{transform:translateX(18px)}
.se-seg{display:flex;background:var(--ground);border-radius:var(--r2);padding:3px}.se-wrap{flex-wrap:wrap}.se-seg label{position:relative;cursor:pointer}.se-seg input{position:absolute;inset:0;opacity:0;cursor:pointer}.se-seg span{display:block;padding:5px 12px;border-radius:9px;font-size:14px}.se-seg input:checked+span{background:var(--raised);color:var(--l1);font-weight:600;box-shadow:inset 0 -2px var(--lamp)}.se-seg input:focus-visible+span{outline:2px solid var(--lamp)}
.se-themes{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px}.se-themes label{cursor:pointer;background:var(--plane);border-radius:var(--r3);padding:8px;font-size:14px;color:var(--l1)}.se-themes label:has(:checked){background:var(--lit);box-shadow:0 0 0 2px var(--lamp)}.se-themes label>span:last-child{display:flex;align-items:center;gap:6px;padding:8px 2px 2px;line-height:1.3}.se-themes input{accent-color:var(--lamp);flex:none}
.se-pv{display:flex;height:76px;border-radius:var(--r1);overflow:hidden;box-shadow:0 0 0 1px var(--edge)}.se-win{flex:1;display:grid;grid-template-columns:34% 1fr;gap:6px;padding:6px;overflow:hidden}.se-win>span{display:flex;flex-direction:column;gap:5px;border-radius:5px;padding:6px}.se-win i{height:4px;border-radius:2px;opacity:.8}.se-win b{margin-top:auto;width:60%;height:10px;border-radius:4px;background:#e8913c}
.se-sample{padding:8px 16px 12px;color:var(--l1);line-height:1.5}.se-size-s{font-size:13px}.se-size-m{font-size:15px}.se-size-l{font-size:19px}
.se-ai{padding:16px}.se-ai+.se-ai{border-top:1px solid var(--line)}.se-aihead{display:flex;align-items:center;gap:8px}.se-aihead h3{flex:1}.se-dot{width:10px;height:10px;border-radius:3px}.se-state{font-size:13.500px;font-weight:600;color:var(--good)}.se-full{color:var(--warn)}
.se-meter{display:grid;grid-template-columns:100px 1fr 72px;gap:12px;align-items:center;font-size:13px;color:var(--l3);margin-top:6px}.se-bar{height:6px;border-radius:3px;background:var(--raised);overflow:hidden}.se-bar i{display:block;height:100%}
.se-actions{display:flex;flex-wrap:wrap;align-items:center;gap:8px}.se-ai .se-actions{margin-top:12px}.se-isdef{font-size:13.500px;font-weight:600;color:var(--l1);padding-right:8px}.se-ok{font-size:14px;color:var(--good)}
.se-btn{display:inline-flex;align-items:center;justify-content:center;min-height:36px;padding:0 14px;border-radius:var(--r2);background:var(--raised);color:var(--l1);font-weight:600;font-size:14px;box-shadow:0 0 0 1px var(--edge) inset}.se-main{background:var(--lamp);color:var(--lamp-ink);box-shadow:none}.se-danger{color:var(--need);background:var(--need-soft);box-shadow:none}.se-wide{width:100%;min-height:44px}.se-btn:disabled,.se-btn[aria-disabled]{opacity:.55;cursor:default}
.se-form{display:flex;flex-direction:column;gap:12px;padding:16px}.se-field{display:flex;flex-direction:column;gap:4px;font-size:14px;color:var(--l2)}.se-field input,.se-time{background:var(--ground);color:var(--l1);border-radius:var(--r2);box-shadow:0 0 0 1px var(--edge) inset;padding:0 12px;height:40px;font-size:16px}.se-field input[aria-invalid]{box-shadow:0 0 0 2px var(--need) inset}.se-field em{font-style:normal;font-size:13px;color:var(--need)}
kbd{font:500 13px var(--mono);background:var(--raised);color:var(--l1);border-radius:6px;padding:2px 8px}
.se-radios label{display:flex;align-items:center;gap:16px;min-height:56px;padding:8px 16px;border-radius:var(--r2);font-size:16px;color:var(--l1)}.se-radios input{width:20px;height:20px;accent-color:var(--lamp)}.se-radios small{display:block;font-size:13.500px;color:var(--l3)}
.se-pair{text-align:center}.se-pair ol{text-align:left;padding-left:20px;margin-bottom:16px;color:var(--l1)}.se-pair li{margin-bottom:6px}.se-qr svg{width:200px;height:200px;border-radius:var(--r2)}.se-digits{font:500 32px var(--mono);color:var(--l1);margin:12px 0 4px}.se-left{color:var(--l3);font-size:14px;margin-bottom:16px}
.se-phone{padding:16px 16px 40px;overscroll-behavior:contain;font-size:16px;-webkit-tap-highlight-color:transparent}.se-phone h1{font-size:30px;margin:8px 0 12px}.se-phone .se-find{margin-bottom:16px}.se-phone .se-find label{height:52px}.se-phone .se-find input{font-size:16px;height:100%}.se-phone .se-hits{margin-top:8px}.se-phone .se-hits button{min-height:56px;align-items:center}
.se-phone button,.se-phone label,.se-sheet button,.se-sheet label{touch-action:manipulation;-webkit-tap-highlight-color:transparent}.se-phone button{user-select:none}
.se-index{margin-bottom:16px}.se-phone .se-nav{height:auto;min-height:72px;gap:16px}.se-phone .se-nav b{font-size:16px}.se-phone .se-nav small{font-size:14px}
.se-phone .se-row{min-height:72px}.se-phone .se-name{font-size:16px}.se-phone .se-txt{flex-basis:160px}.se-phone .se-btn{min-height:48px;font-size:15px}.se-phone .se-actions{gap:8px}.se-phone .se-themes{gap:8px}.se-phone .se-time,.se-phone .se-field input{height:48px}
.se-phone button{transition:background-color 200ms}.se-phone button:not(.se-main):not(.se-danger):active{background:var(--lamp-soft);transition-duration:60ms}
.se-back{display:flex;align-items:center;justify-content:center;width:48px;height:48px;margin-left:-12px;border-radius:50%;color:var(--l1)}
.se-in{animation:se-in 220ms ease-out}.se-out{animation:se-out 220ms ease-out}
@keyframes se-in{from{transform:translateX(32px);opacity:0}}@keyframes se-out{from{transform:translateX(-32px);opacity:0}}
.se-mac .se-card{background:none;padding:0;border-radius:0}.se-mac .se-card>.se-row,.se-mac .se-card>div>.se-row{border-bottom:1px solid var(--line);border-radius:0;padding-inline:4px}.se-mac .se-group{margin-bottom:20px}.se-mk{min-width:112px;text-align:right}.se-mac [data-row=default] .se-txt{flex-basis:120px}.se-mac [data-row=default] .se-row{column-gap:8px}.se-mac [data-row=default] .se-seg span{padding-inline:9px}
:root[data-motion=reduce] *{animation:none!important;transition-duration:1ms!important}
/* Mac: the shared frame */
.se.se-mac{width:var(--frame);max-width:none;margin:0 auto;padding:var(--top) 0 var(--bottom);font-size:14px}
.se-mac header{display:grid;grid-template-columns:var(--list) minmax(0,1fr) 320px;column-gap:var(--gap);align-items:center;height:36px;margin-bottom:24px}
.se-mac h1,.se-mac .se-title{font-size:28px!important;line-height:36px;font-weight:600;margin:0!important;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.se-mac .se-find label{height:36px}.se-mac .se-hits{top:44px}
.se-mac .se-cols{grid-template-columns:var(--list) minmax(0,760px);gap:var(--gap)}
.se-mac .se-nav{height:64px;margin:0 -12px;width:calc(100% + 24px)}.se-mac nav{width:var(--list)}.se-mac .se-nav b{font-size:16px;font-weight:500;line-height:24px}.se-mac .se-nav small{font-size:13px;line-height:20px}
.se-mac .se-nav span{min-width:0}.se-mac .se-caret{left:-12px;top:18px}
.se-mac .se-lead{line-height:20px;margin:0 0 24px}
.se-mac h2{font-size:20px;line-height:28px;margin:0 0 12px}.se-mac h3{font-size:16px;font-weight:500}
.se-mac section{margin-top:0}.se-mac .se-group{margin-bottom:40px}.se-mac .se-note{font-size:13px;padding:8px 0 0}
.se-mac .se-row{min-height:48px;padding-block:8px}.se-mac .se-row:has(.se-help){min-height:64px}
.se-mac .se-card>.se-row,.se-mac .se-card>div>.se-row{padding-inline:0}.se-mac .se-name{font-size:16px;line-height:24px}.se-mac .se-help,.se-mac .se-state,.se-mac .se-isdef{font-size:14px}
.se-mac .se-lit{box-shadow:-12px 0 0 var(--lamp-soft),12px 0 0 var(--lamp-soft)}
.se-mac .se-ai{padding:16px 0}.se-mac .se-form{padding:16px 0}.se-mac .se-meter{margin-top:8px}.se-mac .se-ai .se-actions{margin-top:16px}
.se-mac .se-themes{gap:16px}.se-mac .se-themes label>span:last-child{padding:8px 0 0;gap:8px}
.se-mac .se-sample{padding:8px 0 16px}.se-mac .se-size-s{font-size:13px}.se-mac .se-size-m{font-size:16px}.se-mac .se-size-l{font-size:20px}
.se-mac .se-seg span{padding:4px 12px}.se-mac .se-field input,.se-mac .se-time{font-size:16px}
.se-mac .se-aside{display:none;min-width:0}.se-mac .se-ok{font-size:14px}.se-mac [data-prof] .se-btn{min-width:80px}
.wide .se-mac .se-cols{grid-template-columns:var(--list) minmax(0,760px) 320px;justify-content:space-between}.wide .se-mac .se-aside{display:block;grid-column:3}.wide .se-mac .se-narrow{display:none}
.se-mac .se-steps{padding-left:16px;line-height:24px}.se-mac .se-steps li{margin-bottom:8px}
.se-mini{display:flex;flex-direction:column-reverse;gap:8px;height:216px;padding:8px;border-radius:var(--r2);background:var(--ground);box-shadow:0 0 0 1px var(--edge)}
.se-mini nav{display:flex;gap:4px;align-self:center;padding:4px;border-radius:8px;background:var(--raised)}.se-mini nav i{width:16px;height:8px;border-radius:4px;background:var(--l4)}.se-mini nav i.on{background:var(--lamp)}
.se-mini>div{flex:1;display:flex;flex-direction:column;gap:8px;padding:16px 16px 0}.se-mini b{width:56%;height:12px;border-radius:4px;background:var(--l1)}.se-mini em{height:1px;background:var(--edge);margin:8px 0}.se-mini>div i{height:4px;border-radius:2px;background:var(--l3);width:88%}.se-mini>div i:nth-of-type(2n){width:64%}
.se-mini-s>div i{height:2px}.se-mini-l>div i{height:8px}
.se-mini-rail{flex-direction:row}.se-mini-rail nav{flex-direction:column;align-self:stretch}`;

  (window.Screens ??= {}).settings = { css, mount };
})();
