// Rotary knob control: drag up/down (Shift = fine), mouse wheel, double-click = reset,
// click the value to type an exact number. Linear or logarithmic scale; bipolar arcs from centre.
(function () {
  const SVG = 'http://www.w3.org/2000/svg';
  const A0 = -135, A1 = 135;

  function arcPath(r, a0, a1) {
    const p = (a) => { const t = (a - 90) * Math.PI / 180; return [25 + r * Math.cos(t), 25 + r * Math.sin(t)]; };
    const [x0, y0] = p(a0), [x1, y1] = p(a1);
    return `M ${x0.toFixed(2)} ${y0.toFixed(2)} A ${r} ${r} 0 ${a1 - a0 > 180 ? 1 : 0} 1 ${x1.toFixed(2)} ${y1.toFixed(2)}`;
  }

  function defaultFmt(v, unit) {
    if (unit === 'Hz') return v >= 1000 ? `${(v / 1000).toFixed(v >= 10000 ? 1 : 2).replace(/\.?0+$/, '')}k` : `${Math.round(v)}`;
    if (unit === 's') return v < 1 ? `${Math.round(v * 1000)}ms` : `${v.toFixed(2)}s`;
    if (unit === ':1') return `${v.toFixed(1)}:1`;
    if (unit === 'pan') return Math.abs(v) < 0.005 ? 'C' : `${v < 0 ? 'L' : 'R'}${Math.round(Math.abs(v) * 100)}`;
    if (unit === 'dB') return v <= -60 ? '-∞' : `${v > 0 ? '+' : ''}${v.toFixed(1)}`;
    return `${Math.round(v * 100) / 100}`;
  }

  // opts: { label, value, min, max, step, scale: 'lin'|'log', unit, bipolar, def, size, onInput(v), mixed }
  function createKnob(opts) {
    const { min, max } = opts;
    const log = opts.scale === 'log';
    const toNorm = (v) => log ? Math.log(v / min) / Math.log(max / min) : (v - min) / (max - min);
    const fromNorm = (n) => { n = Math.max(0, Math.min(1, n)); return log ? min * Math.pow(max / min, n) : min + n * (max - min); };
    const snap = (v) => { const s = opts.step || 0; if (s) v = Math.round(v / s) * s; return Math.max(min, Math.min(max, +v.toFixed(6))); };

    const el = document.createElement('div');
    el.className = 'knob' + (opts.size === 'lg' ? ' lg' : '');
    const label = document.createElement('div'); label.className = 'k-label'; label.textContent = opts.label;
    const svg = document.createElementNS(SVG, 'svg'); svg.setAttribute('viewBox', '0 0 50 50'); svg.classList.add('k-dial');
    const mk = (tag, attrs) => { const n = document.createElementNS(SVG, tag); for (const k in attrs) n.setAttribute(k, attrs[k]); svg.append(n); return n; };
    mk('circle', { cx: 25, cy: 25, r: 15, class: 'k-body' });
    mk('path', { d: arcPath(20, A0, A1), class: 'k-track' });
    const val = mk('path', { class: 'k-val' });
    const ptr = mk('line', { x1: 25, y1: 25, x2: 25, y2: 12, class: 'k-ptr' });
    const vtxt = document.createElement('div'); vtxt.className = 'k-value';
    el.append(label, svg, vtxt);
    if (opts.title) el.title = opts.title;

    let value = opts.value, dragging = false;
    function draw() {
      const n = Math.max(0, Math.min(1, toNorm(value)));
      const a = A0 + n * (A1 - A0);
      const from = opts.bipolar ? 0 : A0;
      val.setAttribute('d', Math.abs(a - from) < 0.5 ? '' : arcPath(20, Math.min(from, a), Math.max(from, a)));
      ptr.setAttribute('transform', `rotate(${a} 25 25)`);
      vtxt.textContent = opts.mixed ? '—' : (opts.fmt ? opts.fmt(value) : defaultFmt(value, opts.unit));
      if (opts.unit && !['Hz', 's', ':1', 'pan', 'dB'].includes(opts.unit) && !opts.mixed) vtxt.textContent += opts.unit;
    }
    function setValue(v, emit) {
      v = snap(v);
      if (v === value && !opts.mixed) return;
      value = v; opts.mixed = false; draw();
      if (emit) opts.onInput(v);
    }
    draw();

    // opts.locked() → a reason string while the value is driven by something else (automation).
    const isLocked = () => { const why = opts.locked && opts.locked(); if (why) el.title = why; return !!why; };
    svg.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || isLocked()) return;
      e.preventDefault();
      svg.setPointerCapture(e.pointerId);
      dragging = true; el.classList.add('active');
      let lastY = e.clientY, n = toNorm(value);
      const move = (ev) => {
        const dy = lastY - ev.clientY; lastY = ev.clientY;
        n = Math.max(0, Math.min(1, n + dy / (ev.shiftKey ? 900 : 180)));
        setValue(fromNorm(n), true);
      };
      const up = () => { dragging = false; el.classList.remove('active'); svg.removeEventListener('pointermove', move); };
      svg.addEventListener('pointermove', move);
      svg.addEventListener('pointerup', up, { once: true });
      svg.addEventListener('pointercancel', up, { once: true });
    });
    svg.addEventListener('wheel', (e) => {
      e.preventDefault();
      if (isLocked()) return;
      const n = toNorm(value) + (e.deltaY < 0 ? 1 : -1) * (e.shiftKey ? 0.004 : 0.02);
      setValue(fromNorm(n), true);
    }, { passive: false });
    svg.addEventListener('dblclick', () => { if (opts.def !== undefined && !isLocked()) setValue(opts.def, true); });
    vtxt.addEventListener('click', () => {
      if (isLocked()) return;
      const inp = document.createElement('input');
      inp.type = 'number'; inp.className = 'k-edit'; inp.step = opts.step || 'any';
      inp.value = String(value);
      vtxt.replaceWith(inp); inp.focus(); inp.select();
      const done = (commit) => {
        if (commit) { const x = parseFloat(inp.value); if (!isNaN(x)) setValue(x, true); }
        inp.replaceWith(vtxt); draw();
      };
      inp.addEventListener('keydown', (e) => { e.stopPropagation(); if (e.key === 'Enter') done(true); if (e.key === 'Escape') done(false); });
      inp.addEventListener('blur', () => done(true), { once: true });
    });

    return {
      el,
      set(v) { if (!dragging && v !== value) { value = v; opts.mixed = false; draw(); } },
      get dragging() { return dragging; },
    };
  }

  window.createKnob = createKnob;
})();
