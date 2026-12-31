// PROTOTYPE. Right-click menus that behave like the Mac's own. In the real app these become native system menus.
// Menu.attach(root, (target, event) => items | null)   items: { label, key, run(), danger, off, check, sub:[items] } or '-' for a line. null leaves the system's own menu.
// Text fields always keep the system menu. Selected text: items may read Menu.selection(). Also opens with Shift+F10 or the menu key, and by long press on touch.
// Keys: arrows, Right and Left for submenus, Return, Escape, first letters. Press, drag and release works too.
window.Menu = (() => {
  const css = `.mn{position:fixed;z-index:1000;min-width:214px;max-width:320px;padding:5px;border-radius:11px;background:var(--raised);color:var(--l1);box-shadow:var(--shadow),0 0 0 1px var(--edge);font:14px/1.3 var(--font);user-select:none;animation:mn 90ms ease-out}@keyframes mn{from{opacity:0}}.mn button{display:flex;align-items:center;gap:8px;width:100%;height:30px;padding:0 10px 0 6px;border-radius:7px;text-align:left}.mn button:focus-visible{outline:0}.mn button::before{content:attr(data-c);width:14px;font-size:12px;flex:none}.mn b{font-weight:400;flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.mn small{font-size:13px;color:var(--l3);margin-left:18px}.mn .h{background:var(--lamp);color:var(--lamp-ink)}.mn .h small{color:inherit}.mn [aria-disabled=true]{color:var(--l4);opacity:.65}.mn .d:not(.h){color:var(--need)}.mn hr{border:0;height:1px;margin:5px 10px;background:var(--edge)}@media(pointer:coarse){.mn button{height:48px;font-size:16px}}`;
  document.head.append(Object.assign(document.createElement('style'), { textContent: css }));
  let open = [], focus = null, typed = '', tt = 0, downAt = 0;
  const close = (from = 0) => { open.splice(from).forEach((m) => m.el.remove()); if (!open.length && focus) { focus.focus?.({ preventScroll: true }); focus = null; } };
  const light = (m, i) => { m.i = i; [...m.el.querySelectorAll('button')].forEach((b, j) => { b.classList.toggle('h', j === i); if (j === i) b.focus({ preventScroll: true }); }); };
  const show = (items, x, y, level = 0, box) => {
    close(level); const list = items.filter((x) => x !== '-'), el = document.createElement('div'); el.className = 'mn'; el.setAttribute('role', 'menu');
    items.forEach((it) => { if (it === '-') return el.append(document.createElement('hr')); const b = document.createElement('button'), t = document.createElement('b'), k = document.createElement('small'); b.type = 'button'; b.setAttribute('role', 'menuitem'); b.tabIndex = -1; b.dataset.c = it.check ? '✓' : ''; if (it.danger) b.className = 'd'; if (it.off) b.setAttribute('aria-disabled', 'true'); if (it.sub) b.setAttribute('aria-haspopup', 'menu'); t.textContent = it.label; k.textContent = it.sub ? '›' : it.key || ''; b.append(t, k); el.append(b); });
    document.body.append(el); const r = el.getBoundingClientRect(); let left = x, top = y; if (left + r.width > innerWidth - 8) left = box ? box.left - r.width + 4 : Math.max(8, x - r.width); if (top + r.height > innerHeight - 8) top = Math.max(8, innerHeight - r.height - 8); el.style.left = left + 'px'; el.style.top = top + 'px';
    const m = { el, list, i: -1 }; open.push(m);
    const btns = [...el.querySelectorAll('button')], enter = (i) => { light(m, i); close(level + 1); if (list[i].sub && !list[i].off) sub(m, i, level); };
    btns.forEach((b, i) => { b.addEventListener('pointermove', () => { if (m.i !== i) enter(i); }); b.addEventListener('pointerup', (e) => { e.stopPropagation(); if (Date.now() - downAt > 250) pick(m, i, level); }); }); el.addEventListener('contextmenu', (e) => e.preventDefault());
    return m;
  };
  const sub = (m, i, level) => { const r = m.el.querySelectorAll('button')[i].getBoundingClientRect(); return show(m.list[i].sub, r.right - 2, r.top - 5, level + 1, r); };
  const pick = (m, i, level) => { const it = m.list[i]; if (!it || it.off) return; if (it.sub) return light(sub(m, i, level), 0); close(); it.run?.(); };
  addEventListener('keydown', (e) => { if (!open.length) return; const L = open.length - 1, m = open[L], n = m.list.length, k = e.key; e.preventDefault(); e.stopImmediatePropagation();
    if (k === 'Escape') close(); else if (k === 'ArrowDown') light(m, (m.i + 1) % n); else if (k === 'ArrowUp') light(m, (m.i - 1 + n) % n); else if (k === 'ArrowRight' && m.list[m.i]?.sub) light(sub(m, m.i, L), 0); else if (k === 'ArrowLeft' && L) { close(L); light(open[L - 1], open[L - 1].i); } else if (k === 'Enter' || k === ' ') pick(m, m.i, L); else if (k.length === 1) { typed += k.toLowerCase(); clearTimeout(tt); tt = setTimeout(() => (typed = ''), 600); const i = m.list.findIndex((x) => x.label.toLowerCase().startsWith(typed)); if (i >= 0) light(m, i); } }, true);
  addEventListener('pointerdown', (e) => { if (open.length && !e.target.closest('.mn')) { close(); if (e.button === 0) { e.preventDefault(); e.stopPropagation(); addEventListener('click', (c) => { c.preventDefault(); c.stopPropagation(); }, { capture: true, once: true }); } } }, true);
  addEventListener('blur', () => close()); addEventListener('resize', () => close()); addEventListener('wheel', (e) => { if (open.length && !e.target.closest('.mn')) close(); }, { passive: true });
  const at = (root, get, target, x, y, e) => { if (target.closest('input,textarea,[contenteditable=true]')) return false; const items = get(target, e); if (!items) return false; focus = document.activeElement; downAt = Date.now(); show(items, x, y); return true; };
  return { close, isOpen: () => open.length > 0, selection: () => String(getSelection()).trim(), show: (items, x, y) => { focus = document.activeElement; downAt = 0; show(items, x, y); }, copy: (t) => navigator.clipboard?.writeText(t).catch(() => {}),
    attach(root, get) {
      root.addEventListener('contextmenu', (e) => { if (at(root, get, e.target, e.clientX, e.clientY, e)) e.preventDefault(); });
      root.addEventListener('keydown', (e) => { if ((e.shiftKey && e.key === 'F10') || e.key === 'ContextMenu') { const s = document.querySelector('.row.sel'), t = s && getComputedStyle(s).visibility !== 'hidden' ? s : e.target, r = t.getBoundingClientRect(), it = get(t, e); if (it) { e.preventDefault(); focus = document.activeElement; show(it, r.left + 24, r.top + r.height / 2); light(open[0], 0); } } });
    } };
})();
