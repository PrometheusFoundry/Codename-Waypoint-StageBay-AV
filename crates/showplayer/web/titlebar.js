// Dark title strip: app icon, the application menus (drawn here, run by the main process so every shortcut keeps
// working), and the window title. Windows draws its own min / max / close buttons on the right (title bar overlay).
(function () {
  const $ = (id) => document.getElementById(id);
  const el = (tag, cls, txt) => { const e = document.createElement(tag); if (cls) e.className = cls; if (txt != null) e.textContent = txt; return e; };
  let menus = [], openIdx = -1, panels = [];

  function closeAll() {
    panels.forEach(p => p.remove()); panels = []; openIdx = -1;
    document.querySelectorAll('#menubar .mb-top.open').forEach(b => b.classList.remove('open'));
  }
  // One dropdown panel (submenus open to the right on hover).
  function panel(items, x, y, depth) {
    panels.filter(p => +p.dataset.depth >= depth).forEach(p => p.remove());
    panels = panels.filter(p => +p.dataset.depth < depth);
    const p = el('div', 'mb-panel'); p.dataset.depth = depth;
    for (const it of items) {
      if (it.type === 'separator') { p.append(el('div', 'mb-sep')); continue; }
      const row = el('button', 'mb-item' + (it.enabled ? '' : ' off'));
      const mark = el('span', 'mb-mark');
      if ((it.type === 'checkbox' || it.type === 'radio') && it.checked) mark.append(Icon(it.type === 'radio' ? 'dot' : 'check', 13));
      row.append(mark, el('span', 'mb-label', it.label), el('span', 'mb-accel', it.submenu ? '›' : it.accel || ''));
      if (it.submenu && it.enabled) {
        row.addEventListener('mouseenter', () => { const r = row.getBoundingClientRect(); panel(it.submenu, r.right - 2, r.top - 4, depth + 1); row.classList.add('sub-open'); });
      } else {
        row.addEventListener('mouseenter', () => { panels.filter(q => +q.dataset.depth > depth).forEach(q => q.remove()); panels = panels.filter(q => +q.dataset.depth <= depth); p.querySelectorAll('.sub-open').forEach(r => r.classList.remove('sub-open')); });
        if (it.enabled) row.addEventListener('click', (e) => { e.stopPropagation(); closeAll(); sp.menuClick(it.id); });
      }
      p.append(row);
    }
    document.body.append(p);
    // keep on screen
    const w = p.offsetWidth, h = p.offsetHeight;
    p.style.left = `${Math.max(0, Math.min(x, innerWidth - w - 4))}px`;
    p.style.top = `${Math.max(0, Math.min(y, innerHeight - h - 4))}px`;
    panels.push(p);
    return p;
  }
  function open(i, btn) {
    closeAll(); openIdx = i; btn.classList.add('open');
    const r = btn.getBoundingClientRect();
    panel(menus[i].submenu || [], r.left, r.bottom, 0);
  }
  async function build() {
    menus = await sp.menuGet();
    const bar = $('menubar'); bar.innerHTML = '';
    menus.forEach((m, i) => {
      const b = el('button', 'mb-top', m.label);
      b.addEventListener('mousedown', (e) => { e.preventDefault(); openIdx === i ? closeAll() : open(i, b); });
      b.addEventListener('mouseenter', () => { if (openIdx >= 0 && openIdx !== i) open(i, b); });
      bar.append(b);
    });
  }
  function init() {
    if (!$('titlebar')) return;
    const logo = $('tbIcon'); if (logo && !logo.firstChild) logo.append(Icon('start', 13));
    build();
    sp.on('menu:changed', () => { const was = openIdx; build().then(() => { if (was >= 0) closeAll(); }); });
    document.addEventListener('mousedown', (e) => { if (openIdx >= 0 && !e.target.closest('.mb-panel') && !e.target.closest('#menubar')) closeAll(); }, true);
    window.addEventListener('keydown', (e) => { if (e.key === 'Escape' && openIdx >= 0) { e.stopPropagation(); e.preventDefault(); closeAll(); } }, true);
    window.addEventListener('blur', closeAll);
    window.addEventListener('resize', closeAll);
  }
  window.TitleBar = { setTitle: (t) => { const e = $('tbTitle'); if (e && e.textContent !== t) e.textContent = t; }, close: closeAll };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init); else init();
})();
