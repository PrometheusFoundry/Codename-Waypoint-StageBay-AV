// Cart view: a grid of square buttons, each linked to a cue in the cue list. Squares mirror the
// list's transport state live, coloured by the cart's feedback preset.
// On the EDIT page clicking a square selects it for editing (inspector: Square / Cart Settings tabs);
// on the SHOW page and in the pop-out window clicking plays it.
(function () {
  const M = Model;
  const maker = (doc) => (tag, props = {}, ...kids) => {
    const el = doc.createElement(tag);
    for (const [k, v] of Object.entries(props)) {
      if (v == null) continue;
      if (k === 'class') el.className = v;
      else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
      else if (k in el && typeof v !== 'string') el[k] = v;
      else el.setAttribute(k, v);
    }
    for (const kid of kids.flat()) if (kid != null) el.append(kid);
    return el;
  };
  const MODES = { toggle: 'Start / stop', retrigger: 'Always restart', pause: 'Start / pause' };
  const PRESETS = {
    onair:    { name: 'On-air (red = playing, green = standby)', playing: '#e5484d', standby: '#27d06b', paused: '#f0b429', holding: '#9b2c2f', idle: '#262a33', empty: '#16181d' },
    classic:  { name: 'Classic (green = playing, amber = standby)', playing: '#27d06b', standby: '#f0b429', paused: '#f08c2e', holding: '#3d8bfd', idle: '#262a33', empty: '#16181d' },
    stage:    { name: 'Stage blue (blue = playing, green = standby)', playing: '#3d8bfd', standby: '#27d06b', paused: '#f0b429', holding: '#a371f7', idle: '#262a33', empty: '#16181d' },
    contrast: { name: 'High contrast (white = playing)', playing: '#ffffff', standby: '#ffe14d', paused: '#ff8c1a', holding: '#4fc3ff', idle: '#101010', empty: '#000000' },
  };
  const CUE_MIME = 'application/x-showplayer-cues', CELL_MIME = 'application/x-showplayer-cell';
  // Black or white text, whichever reads better on a background colour.
  const textOn = (hex) => {
    const n = parseInt((hex || '#000').slice(1), 16);
    const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255];
    return (0.299 * r + 0.587 * g + 0.114 * b) > 150 ? '#111' : '#fff';
  };
  const colorCss = (c) => !c ? '' : c.startsWith('#') ? c : `var(--c-${c})`;

  class CartView {
    static normalize(cart) {
      if (!cart.feedback) cart.feedback = { preset: 'onair', ...PRESETS.onair };
      delete cart.feedback.name;
      return cart;
    }
    static applyPreset(cart, key) {
      const p = PRESETS[key];
      if (p) { const { name, ...colors } = p; cart.feedback = { preset: key, ...colors }; }
      else cart.feedback.preset = 'custom';
    }

    constructor(app, root, { popout = false } = {}) {
      this.app = app; this.root = root; this.doc = root.ownerDocument; this.h = maker(this.doc);
      this.popout = popout;
      this.cartId = app.show.carts[0] && app.show.carts[0].id;
      this.sel = null; this.cells = [];
      this.ro = new this.doc.defaultView.ResizeObserver(() => this.layout());
      this.build();
    }
    get cart() { const cs = this.app.show.carts; return cs.find(c => c.id === this.cartId) || cs[0]; }
    get editMode() { return !this.popout && this.app.page === 'edit'; }

    build() {
      const h = this.h, app = this.app, cart = this.cart;
      this.root.innerHTML = '';
      if (!cart) return;
      CartView.normalize(cart);
      this.cartId = cart.id;
      if (this.popout) this.root.append(this.buildTransport());
      const tabs = h('div', { class: 'cart-tabs' },
        ...app.show.carts.map(c => h('button', { class: 'cart-tab' + (c.id === cart.id ? ' active' : ''),
          onclick: () => { this.cartId = c.id; this.sel = null; this.build(); if (!this.popout) { app.renderSideNav(); app.inspector.render(); } },
          oncontextmenu: (e) => { e.preventDefault(); app.cartMenu(c.id, e, e.currentTarget); } }, c.name)));
      if (this.editMode) tabs.append(h('button', { class: 'cart-tab add', title: 'New cart page', onclick: () => { const c = app.addCart(); this.cartId = c.id; this.sel = null; this.build(); app.inspector.render(); } }, '+'));
      const ctl = h('div', { class: 'cart-ctl' },
        h('span', { class: 'dim' }, this.editMode ? 'Click a square to edit it · drag cues, files or squares' : 'Click or Space plays the selected square · arrows move'));
      this.mpBtn = null; this.laBtn = null; this.efBtn = null; this.elBtn = null;
      if (!this.editMode) {
        this.mpBtn = h('button', { class: 'mp-btn', title: 'This cart only — MULTIPLAY ON: squares play together. OFF: starting a square stops the other cues of this cart.', onclick: () => app.setMultiplay(!app.cartMode(this.cartId).multiplay, this.cartId) });
        this.laBtn = h('button', { class: 'mp-btn', title: 'This cart only — LOOP ALL ON: its audio/video cues loop. OFF: each cue uses its own play count.', onclick: () => app.setLoopAll(!app.cartMode(this.cartId).loopAll, this.cartId) });
        ctl.append(this.laBtn, this.mpBtn);
      } else {
        this.efBtn = h('button', { class: 'mp-btn', title: 'When on, the cue being edited follows the square clicked on the Show page or in the pop-out cart.', onclick: () => app.setEditFollow(!app.editFollowShow) });
        this.elBtn = h('button', { class: 'mp-btn', title: 'EDIT LOOP ON: playing / stopping a cue never moves the selection to the next one — play the same cue again and again while you adjust it.', onclick: () => app.setEditLoop(!app.editLoop) });
        ctl.append(this.efBtn, this.elBtn);
      }
      this.renderMultiplay();
      if (!this.popout) ctl.append(h('button', { class: 'cbtn', title: 'Open this cart in its own window (e.g. on a touchscreen)', onclick: () => app.popOutCart(cart.id) }, Icon.label('popout', 'Pop out')));
      this.root.append(h('div', { class: 'cart-head' }, tabs, ctl));

      this.grid = h('div', { class: 'cart-grid' + (this.editMode ? ' editing' : ' playing') });
      this.gridWrap = h('div', { class: 'cart-gridwrap' }, this.grid);
      this.root.append(this.gridWrap);
      // Pop-out window: its own scrub strip (selected square), hide/show like the main one.
      if (this.popout) {
        if (this.scrub) this.scrub.destroy();
        const el = h('section', { class: 'scrub-panel' });
        this.root.append(el);
        this.scrub = new ScrubPanel(app, { el, key: 'sp.popscrub', target: ScrubPanel.cartTarget(app, this), onResize: () => this.layout() });
      }
      this.ro.disconnect(); this.ro.observe(this.gridWrap);
      this.renderGrid();
    }

    renderMultiplay() {
      const app = this.app;
      const m = app.cartMode(this.cartId);
      if (this.mpBtn) { this.mpBtn.textContent = m.multiplay ? 'MULTIPLAY ON' : 'MULTIPLAY OFF'; this.mpBtn.classList.toggle('on', m.multiplay); }
      if (this.laBtn) { this.laBtn.textContent = m.loopAll ? 'LOOP ALL ON' : 'LOOP ALL OFF'; this.laBtn.classList.toggle('on', m.loopAll); }
      if (this.efBtn) { this.efBtn.textContent = app.editFollowShow ? 'EDIT FOLLOWS SHOW: ON' : 'EDIT FOLLOWS SHOW: OFF'; this.efBtn.classList.toggle('on', app.editFollowShow); }
      if (this.elBtn) { this.elBtn.textContent = app.editLoop ? 'EDIT LOOP: ON' : 'EDIT LOOP: OFF'; this.elBtn.classList.toggle('on', !!app.editLoop); }
    }

    buildTransport() {
      const h = this.h, app = this.app;
      this.ptStandby = h('div', { class: 'pt-standby' });
      this.ptTime = h('div', { class: 'pt-time' });
      this.ptPause = h('button', { class: 'tbtn', onclick: () => app.pb('togglePauseAll') }, Icon.label('pause', 'Pause All'));
      // Fixed layout: [standby | buttons (centred) | timer]. Text never moves the buttons.
      this.ptClock = h('div', { class: 'pt-clock' }); this.ptLabel = h('div', { class: 'pt-label' });
      this.ptTime.append(this.ptClock, this.ptLabel);
      return h('div', { class: 'pop-transport' },
        h('div', { class: 'pt-sb' }, h('div', { class: 'label' }, 'STANDING BY · SPACE / CLICK TO PLAY'), this.ptStandby),
        h('div', { class: 'pt-btns' }, this.ptPause,
          h('button', { class: 'tbtn', onclick: () => app.pb('hardStop') }, Icon.label('stop', 'Stop All')),
          h('button', { class: 'tbtn danger', onclick: () => app.pb('panic') }, 'PANIC'),
          h('button', { class: 'tbtn', title: 'Reset cues: clear the greyed-out played state', onclick: () => app.resetPlayed() }, Icon.label('reset', 'Reset Cues'))),
        this.ptTime);
    }

    applyFeedback() {
      const fb = this.cart.feedback, g = this.grid.style;
      for (const k of ['playing', 'standby', 'paused', 'holding', 'idle', 'empty']) g.setProperty(`--fb-${k}`, fb[k]);
      g.setProperty('--fb-playing-text', textOn(fb.playing));
      g.setProperty('--fb-paused-text', textOn(fb.paused));
      g.setProperty('--fb-holding-text', textOn(fb.holding));
      g.setProperty('--fb-idle-text', textOn(fb.idle));
    }

    renderGrid() {
      const h = this.h, app = this.app, cart = this.cart;
      if (!this.grid || !cart) return;
      CartView.normalize(cart);
      this.applyFeedback();
      this.grid.innerHTML = '';
      this.cells = [];
      const total = cart.cols * cart.rows;
      const edit = this.editMode;
      for (let i = 0; i < total; i++) {
        const b = cart.buttons[i];
        const cue = b && app.find(b.cueId);
        const cell = h('div', { class: 'cell' + (cue ? '' : ' empty') + (this.isSel(i) ? ' sel' : '') });
        cell.dataset.idx = i;
        if (cue) {
          const color = colorCss(b.color || cue.color);
          if (color) { cell.classList.add('colored'); cell.style.setProperty('--sq', color); }
          if (b.color && b.color.startsWith('#')) cell.style.setProperty('--sq-text', textOn(b.color));
          const prog = h('div', { class: 'cprog' });
          const time = h('div', { class: 'ctime' });
          cell.append(prog,
            h('div', { class: 'ctop' }, h('span', { class: 'cnum' }, cue.number), h('span', { class: 'cicon' }, Icon(M.TYPES[cue.type].icon, 14)), h('span', { class: 'ckey' }, cue.linkNext ? Icon('link', 12) : null, cue.hotkey || '')),
            ...(() => { const th = app.thumbFor(cue); return th ? [h('img', { class: 'cthumb', src: th, alt: '', draggable: 'false' })] : []; })(),
            h('div', { class: 'clabel' }, b.label || cue.name),
            time);
          if (!edit) {
            const stop = (fn) => (e) => { e.stopPropagation(); e.preventDefault(); fn(); };
            cell.append(h('div', { class: 'cctl' },
              h('button', { title: 'Pause / resume', onpointerdown: stop(() => app.pb('togglePause', { id: cue.id })) }, Icon('pause', 13)),
              h('button', { title: 'Stop', onpointerdown: stop(() => app.pb('stop', { id: cue.id })) }, Icon('stop', 13))));
          }
          this.cells.push({ cell, cue, prog, time, cls: '' });
          cell.draggable = edit;
        } else {
          cell.append(h('div', { class: 'cplus' }, edit ? '+' : ''));
        }
        cell.addEventListener('pointerdown', (e) => {
          if (e.button !== 0) return;
          // Pressing a tile that is part of a multi-selection keeps the selection, so it can be dragged as a
          // group (plain or Shift). A plain click without dragging then selects just that tile.
          if (edit && !(e.ctrlKey || e.metaKey) && this.multi && this.multi.size > 1 && this.multi.has(i)) { this.pendingSingle = e.shiftKey ? null : i; return; }
          this.pendingSingle = null;
          if (edit) this.select(i, { additive: e.ctrlKey || e.metaKey, range: e.shiftKey });
          else { this.select(i, { quiet: true }); if (cue) this.trigger(b, cue, i); }
        });
        cell.addEventListener('pointerup', () => { if (edit && this.pendingSingle === i) { this.pendingSingle = null; this.select(i); } });
        cell.addEventListener('contextmenu', (e) => { e.preventDefault(); if (edit) this.select(i); });
        if (edit) {
          cell.addEventListener('dragstart', (e) => {
            // Dragging one of several selected squares moves them all (same layout).
            this.pendingSingle = null; // dragging, not clicking: keep the whole selection
            const group = this.isSel(i) && this.multi && this.multi.size > 1 ? [...this.multi] : [i];
            e.dataTransfer.setData(CELL_MIME, JSON.stringify({ from: i, group }));
            e.dataTransfer.effectAllowed = 'move';
          });
          cell.addEventListener('dragover', (e) => {
            const t = [...e.dataTransfer.types];
            if (!t.includes('Files') && !t.includes(CUE_MIME) && !t.includes(CELL_MIME)) return;
            e.preventDefault(); e.stopPropagation();
            e.dataTransfer.dropEffect = t.includes(CELL_MIME) ? 'move' : 'copy';
            cell.classList.add('dropping');
          });
          cell.addEventListener('dragleave', () => cell.classList.remove('dropping'));
          cell.addEventListener('drop', (e) => { e.preventDefault(); e.stopPropagation(); cell.classList.remove('dropping'); this.onDrop(e, i); });
        }
        this.grid.append(cell);
      }
      this.layout();
      this.tick();
    }

    layout() {
      const cart = this.cart;
      if (!cart || !this.gridWrap) return;
      const gap = 8, W = this.gridWrap.clientWidth - 16, H = this.gridWrap.clientHeight - 16;
      const size = Math.max(40, Math.floor(Math.min((W - gap * (cart.cols - 1)) / cart.cols, (H - gap * (cart.rows - 1)) / cart.rows)));
      this.grid.style.gridTemplateColumns = `repeat(${cart.cols}, ${size}px)`;
      this.grid.style.gridTemplateRows = `repeat(${cart.rows}, ${size}px)`;
      this.grid.style.setProperty('--cs', size + 'px');
    }

    trigger(b, cue, idx = this.sel) { this.app.cartFire(b, cue, this, idx); }

    // sel = primary/anchor square (null = nothing selected); multi = all selected squares.
    isSel(i) { return this.sel != null && (this.multi ? this.multi.has(i) : this.sel === i); }
    selectedSquares() { if (this.sel == null) return []; return this.multi && this.multi.size ? [...this.multi].sort((a, b) => a - b) : [this.sel]; }
    markSel() { if (this.grid) for (const el of this.grid.children) el.classList.toggle('sel', this.isSel(+el.dataset.idx)); }

    // quiet = Show page / pop-out: just move the selection outline (and, with EDIT FOLLOWS SHOW on,
    // make the edit selection follow). additive (Ctrl) / range (Shift) = multi-select on the Edit page.
    select(i, { quiet = false, additive = false, range = false, keepMulti = false } = {}) {
      const app = this.app;
      if (range && this.sel != null) {
        this.multi = new Set();
        for (let k = Math.min(this.sel, i); k <= Math.max(this.sel, i); k++) this.multi.add(k);
      } else if (additive) {
        this.multi = this.multi || new Set(this.sel != null ? [this.sel] : []);
        if (this.multi.has(i) && this.multi.size > 1) this.multi.delete(i); else this.multi.add(i);
        this.sel = i;
      } else if (keepMulti && this.multi && this.multi.has(i)) { this.sel = i; }
      else { this.multi = new Set([i]); this.sel = i; }
      this.markSel();
      const b = this.cart.buttons[i];
      const cue = b && app.find(b.cueId);
      if (quiet) {
        if (app.editFollowShow && cue) {
          const main = app.cartView;
          if (main !== this && main.cartId === this.cartId) { main.sel = i; main.multi = new Set([i]); main.markSel(); }
          app.selection = new Set([cue.id]); app.anchor = cue.id;
          app.renderListClasses();
          if (app.page === 'edit') app.inspector.render();
        }
        return;
      }
      const cues = this.selectedSquares().map(k => this.cart.buttons[k]).map(x => x && app.find(x.cueId)).filter(Boolean);
      const ins = app.inspector;
      if (ins.tab === 'cartgrid' || !cue) ins.tab = 'square';
      app.selection = new Set(cues.map(c => c.id)); app.anchor = cue ? cue.id : null;
      app.renderListClasses(); ins.render(); app.renderLibSel();
    }

    assign(i, cueId) {
      const cart = this.cart;
      if (!cueId) this.app.snapshot('Clear square'); // assigning isn't an undo step (undo never removes a tile)
      if (!cueId) delete cart.buttons[i];
      else cart.buttons[i] = { mode: 'toggle', label: '', color: '', ...(cart.buttons[i] || {}), cueId };
      this.app.markDirty();
      this.app.refreshCarts();
    }
    // Grow the grid one step, staying as square as possible (4×4 → 4×5 → 5×5 → 5×6 …, max 24 × 16).
    // Tiles keep their row / column. Returns where square `track` is after the resize.
    growCart(track) {
      const cart = this.cart, oc = cart.cols;
      let c = cart.cols, r = cart.rows;
      if (r <= c && r < 16) r++; else if (c < 24) c++; else if (r < 16) r++; else return track;
      const nb = {};
      for (const [k, b] of Object.entries(cart.buttons)) { const idx = +k; nb[Math.floor(idx / oc) * c + (idx % oc)] = b; }
      cart.buttons = nb; cart.cols = c; cart.rows = r;
      return track == null ? track : Math.floor(track / oc) * c + (track % oc);
    }
    freeAfter(i) {
      const cart = this.cart; let free = 0;
      for (let k = i + 1; k < cart.cols * cart.rows; k++) if (!(cart.buttons[k] && this.app.find(cart.buttons[k].cueId))) free++;
      return free;
    }

    // First cue goes on the target square, the rest fill the next empty squares. If they don't all fit,
    // the cart grows (only then) so every cue gets a square.
    fill(i, ids) {
      const cart = this.cart, before = `${cart.cols}×${cart.rows}`;
      while (this.freeAfter(i) < ids.length - 1 && (cart.cols < 24 || cart.rows < 16)) i = this.growCart(i);
      if (`${cart.cols}×${cart.rows}` !== before) { this.app.toast(`Cart grew to ${cart.cols} × ${cart.rows} so all ${ids.length} cues fit`); this.build(); }
      const total = cart.cols * cart.rows;
      let idx = i;
      ids.forEach((id, n) => {
        if (n > 0) { idx++; while (idx < total && cart.buttons[idx] && this.app.find(cart.buttons[idx].cueId)) idx++; }
        if (idx < total) cart.buttons[idx] = { mode: 'toggle', label: '', color: '', ...(n === 0 ? cart.buttons[idx] || {} : {}), cueId: id };
      });
      this.app.markDirty();
      this.app.refreshCarts();
      if (this.editMode) this.select(i);
    }

    async onDrop(e, i) {
      const dt = e.dataTransfer, cart = this.cart;
      if (dt.files && dt.files.length) {
        const paths = [...dt.files].map(f => sp.pathForFile(f)).filter(Boolean);
        const cues = await this.app.addFiles(paths, { append: true });
        if (cues.length) this.fill(i, cues.map(c => c.id));
        return;
      }
      const cell = dt.getData(CELL_MIME);
      if (cell !== '') {
        let info; try { info = JSON.parse(cell); } catch { info = { from: parseInt(cell, 10), group: [parseInt(cell, 10)] }; }
        if (typeof info === 'number') info = { from: info, group: [info] };
        this.moveSquares(info.group, info.from, i);
        return;
      }
      const ids = JSON.parse(dt.getData(CUE_MIME) || '[]');
      if (ids.length) this.fill(i, ids);
    }

    // Move squares (one or several, keeping their layout) so that `from` lands on `to`. Squares in the
    // way swap into the places the moved ones left.
    moveSquares(group, from, to) {
      const cart = this.cart, cols = cart.cols, total = cols * cart.rows;
      const dr = Math.floor(to / cols) - Math.floor(from / cols), dc = (to % cols) - (from % cols);
      if (!dr && !dc) return;
      const dest = group.map(k => { const r = Math.floor(k / cols) + dr, c = (k % cols) + dc; return r < 0 || c < 0 || c >= cols || r >= cart.rows ? -1 : r * cols + c; });
      if (dest.some(d => d < 0 || d >= total)) { this.app.toast('Those squares don\'t fit there — move them less far.'); return; }
      this.app.snapshot(group.length > 1 ? `Move ${group.length} squares` : 'Move square');
      const moving = group.map(k => cart.buttons[k]);
      const gset = new Set(group), dset = new Set(dest);
      const displaced = dest.filter(d => !gset.has(d) && cart.buttons[d]).map(d => cart.buttons[d]);
      group.forEach(k => delete cart.buttons[k]);
      dest.forEach((d, n) => { if (moving[n]) cart.buttons[d] = moving[n]; else delete cart.buttons[d]; });
      const freed = group.filter(k => !dset.has(k));
      displaced.forEach((b, n) => { if (freed[n] != null) cart.buttons[freed[n]] = b; });
      this.app.markDirty(); this.app.refreshCarts();
      this.multi = new Set(dest); this.sel = dest[group.indexOf(from)];
      this.markSel();
      this.select(this.sel, { additive: false, keepMulti: true });
    }

    // ---------- copy / paste squares (exact copies: each pasted square gets its own cue) ----------
    async copySquares() {
      const sqs = this.selectedSquares().filter(k => this.cart.buttons[k] && this.app.find(this.cart.buttons[k].cueId));
      if (!sqs.length) { this.app.toast('Select a square with a cue first'); return false; }
      await this.app.vst.collectStates();
      const cols = this.cart.cols, a = Math.min(...sqs);
      const r0 = Math.min(...sqs.map(k => Math.floor(k / cols))), c0 = Math.min(...sqs.map(k => k % cols));
      this.app.cartClipboard = sqs.map(k => ({ dr: Math.floor(k / cols) - r0, dc: (k % cols) - c0, button: { ...this.cart.buttons[k] }, cue: JSON.stringify(this.app.find(this.cart.buttons[k].cueId)) }));
      this.app.toast(`Copied ${sqs.length} square${sqs.length > 1 ? 's' : ''} — select a square and paste (Ctrl+V)`);
      return a != null;
    }
    pasteSquares() {
      const clip = this.app.cartClipboard;
      if (!clip || !clip.length) { this.app.toast('Nothing copied yet — select a square and press Ctrl+C'); return; }
      if (this.sel == null) { this.app.toast('Select the square to paste to'); return; }
      const cart = this.cart;
      // Not enough room to the right / below the destination: grow the cart (as square as possible).
      { const r = Math.floor(this.sel / cart.cols), c = this.sel % cart.cols;
        const needR = r + Math.max(...clip.map(x => x.dr)) + 1, needC = c + Math.max(...clip.map(x => x.dc)) + 1;
        const before = cart.cols * cart.rows;
        while ((cart.cols < needC || cart.rows < needR) && (cart.cols < 24 || cart.rows < 16)) this.sel = this.growCart(this.sel);
        if (cart.cols * cart.rows !== before) this.app.toast(`Cart grew to ${cart.cols} × ${cart.rows} to fit the pasted squares`); }
      const cols = cart.cols, r0 = Math.floor(this.sel / cols), c0 = this.sel % cols;
      let n = parseFloat(Model.nextNumber(this.app.show.cues));
      const newCues = [], dests = [];
      for (const it of clip) {
        const r = r0 + it.dr, c = c0 + it.dc;
        if (c >= cols || r >= cart.rows) continue;
        const cue = this.app.cloneCue(JSON.parse(it.cue));
        Model.walk([cue], x => { if (x.number) x.number = String(n++); });
        newCues.push(cue);
        cart.buttons[r * cols + c] = { ...it.button, cueId: cue.id };
        dests.push(r * cols + c);
      }
      if (!newCues.length) { this.app.toast('No room there'); return; }
      this.app.show.cues.push(...newCues);
      Model.walk(newCues, c => { if (c.vst && c.vst.slots.length) this.app.vst.ensure(c); });
      this.app.preloadLoops(newCues);
      this.app.markDirty(); this.app.renderList(); this.app.refreshCarts();
      this.multi = new Set(dests); this.sel = dests[0]; this.markSel();
      this.select(this.sel, { keepMulti: true });
      this.app.toast(`Pasted ${newCues.length} square${newCues.length > 1 ? 's' : ''} (new cue copies, added to the end of the list)`);
    }
    // Delete in a cart removes the selected squares only — the cues stay in the list (and other squares).
    clearSelected() {
      const sqs = this.selectedSquares().filter(k => this.cart.buttons[k]);
      if (!sqs.length) return;
      this.app.snapshot(sqs.length > 1 ? 'Clear squares' : 'Clear square');
      sqs.forEach(k => delete this.cart.buttons[k]);
      this.app.markDirty(); this.app.refreshCarts(); this.app.inspector.render();
    }

    // Kept for callers that refresh the editor after edits; editing now lives in the inspector.
    renderEditor() {}

    // Every tick: mirror the list's transport state onto the squares.
    tick() {
      const app = this.app;
      if (this.scrub) this.scrub.tick();
      for (const c of this.cells) {
        const run = app.rs.get(c.cue.id);
        let cls = run ? run.state : (app.playhead === c.cue.id ? 'standby' : '');
        if (run && run.preview && run.state !== 'paused' && run.state !== 'stopping') cls = 'preview';
        const played = !run && app.played.has(c.cue.id);
        const key = cls + (played ? '|played' : '');
        if (key !== c.cls) {
          c.cell.classList.remove('prewait', 'running', 'paused', 'holding', 'stopping', 'standby', 'preview', 'played');
          if (cls) c.cell.classList.add(cls);
          if (played) c.cell.classList.add('played');
          c.cls = key;
        }
        if (run) {
          const tm = app.timeFor(run);
          if (c.time.textContent !== tm.text) c.time.textContent = tm.text;
          const wl = app.warnLevel(tm); if (c.wl !== wl) { c.time.classList.toggle('t-warn', wl === 'warn'); c.time.classList.toggle('t-crit', wl === 'crit'); c.wl = wl; }
          c.prog.style.width = `${tm.frac * 100}%`;
        } else {
          const d = app.durationText(c.cue);
          if (c.time.textContent !== d) c.time.textContent = d;
          if (c.wl) { c.time.classList.remove('t-warn', 't-crit'); c.wl = ''; }
          if (c.prog.style.width !== '0px') c.prog.style.width = '0px';
        }
      }
      if (this.popout && this.ptStandby) {
        const ph = app.find(app.playhead);
        const st = ph ? `${ph.number ? ph.number + ' · ' : ''}${ph.name}` : '— end of list —';
        if (this.ptStandby.textContent !== st) this.ptStandby.textContent = st;
        const big = document.getElementById('bigTimer'), lab = document.getElementById('bigTimerLabel');
        if (this.ptClock.textContent !== big.textContent) this.ptClock.textContent = big.textContent;
        if (this.ptLabel.textContent !== lab.textContent) { this.ptLabel.textContent = lab.textContent; this.ptLabel.title = lab.textContent; }
        this.ptClock.classList.toggle('t-warn', big.classList.contains('warn')); this.ptClock.classList.toggle('t-crit', big.classList.contains('crit'));
        const paused = (app.snap?.runs || []).some(r => r.state === 'paused');
        const pp = paused ? 'resume' : 'pause';
        if (this.ptPause.dataset.s !== pp) { this.ptPause.dataset.s = pp; this.ptPause.replaceChildren(Icon.label(paused ? 'start' : 'pause', paused ? 'Resume All' : 'Pause All')); }
      }
    }

    destroy() { this.ro.disconnect(); }
  }
  CartView.MODES = MODES;
  CartView.PRESETS = PRESETS;

  window.CartView = CartView;
})();
