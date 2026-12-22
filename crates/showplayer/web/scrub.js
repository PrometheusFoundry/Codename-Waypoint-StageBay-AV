// Scrub panel: collapsible, resizable strip that shows the waveform of the selected cue and acts as a
// jog/scrub bar (the cue follows the pointer). Used in the main window (Show page, and List view on the
// Edit page) and in the pop-out cart window. The inspector's trim waveforms edit; this one only scrubs.
(function () {
  const M = Model;
  const store = { get(k, d) { try { const v = localStorage.getItem(k); return v == null ? d : JSON.parse(v); } catch { return d; } },
    set(k, v) { try { localStorage.setItem(k, JSON.stringify(v)); } catch {} } };

  class ScrubPanel {
    // opts: { el, target() → cue|null, visible() → bool, key (storage prefix), onResize() }
    constructor(app, opts) {
      this.app = app;
      this.opts = opts;
      this.el = opts.el;
      this.doc = this.el.ownerDocument;
      this.win = this.doc.defaultView;
      this.key = opts.key || 'sp.scrub';
      this.collapsed = store.get(this.key + '.collapsed', false);
      this.height = store.get(this.key + '.height', 130);
      this.cue = undefined; this.wv = null;
      const d = this.doc, mk = (tag, cls, text) => { const e = d.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };
      this.grip = mk('div', 'sc-grip'); this.grip.title = 'Drag to resize · double-click to hide / show';
      this.title = mk('span', 'sc-title');
      this.toggle = mk('button', 'sc-toggle');
      this.toggle.addEventListener('click', () => this.setCollapsed(!this.collapsed));
      const head = mk('div', 'sc-head');
      head.append(mk('span', 'sc-label', 'SCRUB'), this.title, this.toggle);
      this.body = mk('div', 'sc-body');
      this.el.innerHTML = '';
      // Header + body sit in a size-contained box: loading another cue's waveform re-lays out just the panel,
      // not the whole window (the grip stays outside so it isn't clipped).
      const inner = mk('div', 'sc-inner');
      inner.append(head, this.body);
      this.el.append(this.grip, inner);
      this.grip.addEventListener('dblclick', () => this.setCollapsed(!this.collapsed));
      this.grip.addEventListener('pointerdown', (e) => {
        if (this.collapsed) { this.setCollapsed(false); return; }
        e.preventDefault();
        const y0 = e.clientY, h0 = this.el.offsetHeight;
        const move = (ev) => { this.height = Math.max(80, Math.min(Math.round(this.win.innerHeight * 0.5), h0 - (ev.clientY - y0))); this.apply(); };
        const up = () => { this.win.removeEventListener('pointermove', move); store.set(this.key + '.height', this.height); this.resized(); };
        this.win.addEventListener('pointermove', move);
        this.win.addEventListener('pointerup', up, { once: true });
      });
      this.apply();
    }
    resized() { if (this.opts.onResize) setTimeout(() => this.opts.onResize(), 0); }
    setCollapsed(c) { this.collapsed = c; store.set(this.key + '.collapsed', c); this.apply(); this.resized(); }
    apply() {
      // Main window: shown / hidden from the status-bar button — hidden = gone entirely (no strip left).
      if (this.opts.external) { this.toggle.style.display = 'none'; this.el.classList.toggle('sc-off', this.collapsed); this.opts.external(this.collapsed); }
      this.el.classList.toggle('collapsed', this.collapsed && !this.opts.external);
      this.el.style.height = this.collapsed ? '' : `${this.height}px`;
      this.toggle.textContent = this.collapsed ? '▴ Show scrub' : '▾ Hide';
      this.toggle.title = this.collapsed ? 'Show the scrub waveform' : 'Hide the scrub waveform';
    }

    tick() {
      const vis = this.opts.visible ? this.opts.visible() : true;
      this.el.classList.toggle('hidden', !vis);
      if (!vis) return;
      if (this.collapsed && this.opts.external) { if (this.wv || this.cue !== undefined) this.sleep(); return; }
      const cue = this.opts.target();
      const media = cue && (cue.type === 'video' || cue.type === 'audio') && cue.file ? cue : null;
      if (cue !== this.cue || (media && (!this.wv || this.wv.cue.file !== media.file))) {
        this.cue = cue;
        if (this.wv) { this.wv.destroy(); this.wv = null; }
        this.body.innerHTML = '';
        if (media) { this.wv = new WaveformView(this.app, media, { mode: 'scrub', doc: this.doc }); this.body.append(this.wv.el); }
        else {
          const m = this.doc.createElement('div'); m.className = 'sc-empty';
          m.textContent = cue ? `${M.TYPES[cue.type].label} cue — nothing to scrub. Select a video or audio cue.` : 'Select a video or audio cue to scrub it.';
          this.body.append(m);
        }
        this.title.replaceChildren(...(cue ? [Icon.label(M.TYPES[cue.type].icon, `${cue.number ? cue.number + ' · ' : ''}${cue.name}`, 14)] : []));
      }
      if (this.wv && !this.collapsed) this.wv.tick();
    }
    // Hidden: drop the waveform view entirely (nothing drawn or ticking).
    sleep() { if (this.wv) { this.wv.destroy(); this.wv = null; } this.cue = undefined; this.body.innerHTML = '';
    }
    destroy() { if (this.wv) this.wv.destroy(); }
  }

  // Selected cue of a cart view (its selected square).
  ScrubPanel.cartTarget = (app, cv) => () => { const b = cv.sel != null && cv.cart && cv.cart.buttons[cv.sel]; return b ? app.find(b.cueId) : null; };

  window.ScrubPanel = ScrubPanel;
})();
