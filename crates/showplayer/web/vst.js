// VST3 support (renderer side): plugin list, per-cue insert chains, plugin windows, state,
// and the AudioWorklet insert that routes a cue's audio through the native host.
(function () {
  const M = Model;
  const WORKLET_URL = new URL('vst-worklet.js', location.href).href;
  const h = (tag, props = {}, ...kids) => {
    const el = document.createElement(tag);
    for (const [k, v] of Object.entries(props)) {
      if (v == null) continue;
      if (k === 'class') el.className = v;
      else if (k === 'style') el.setAttribute('style', v);
      else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
      else if (k in el && typeof v !== 'string') el[k] = v;
      else el.setAttribute(k, v);
    }
    for (const kid of kids.flat()) if (kid != null) el.append(kid);
    return el;
  };

  class VstHost {
    constructor(app) {
      this.app = app;
      this.status = { available: false, running: false, reason: 'Starting…' };
      this.plugins = [];
      this.loaded = new Map();   // `${cueId}/${slotId}` -> { ok, name, error, latency }
      this.pendingPorts = new Map();
      this.portSeq = 0;
      window.addEventListener('message', (e) => {
        const info = e.data && e.data.spVstPort;
        if (!info || !e.ports[0]) return;
        const p = this.pendingPorts.get(info.req);
        if (p) { this.pendingPorts.delete(info.req); p({ port: e.ports[0], portId: info.portId }); }
      });
      sp.vstOn((ev) => this.onEvent(ev));
      this.refreshStatus();
    }

    async refreshStatus() {
      this.status = await sp.vstStatus();
      this.plugins = this.status.plugins || [];
      if (this.app.inspector && this.app.inspector.tab === 'vst') this.app.inspector.render();
      return this.status;
    }
    async rescan() {
      this.app.toast('Scanning VST3 plugins…');
      const r = await sp.vstScan();
      this.plugins = r.plugins || [];
      this.app.toast(`Found ${this.plugins.length} VST3 effect(s)${r.failed ? `, ${r.failed} failed to load` : ''}`, r.failed ? 'error' : 'ok');
      return r;
    }

    onEvent(ev) {
      if (ev.ev === 'edited') this.app.markDirty();
      else if (ev.ev === 'host-exit') {
        this.loaded.clear();
        this.status.running = false;
        if (!this.app.isPlayback) this.app.toast('VST host stopped — plugins will reload on next use. ' + (ev.reason || ''), 'error'); // (split: the UI shows it, playback only acts)
        // The insert worklet would output silence: put every running cue back on the dry path.
        let n = 0;
        this.hostGen = (this.hostGen || 0) + 1; // attaches still waiting for a port see this and bail to dry
        for (const run of this.app.engine ? this.app.engine.runs.values() : []) { // split UI: the playback window's own VstHost handles the runs
          if (!(run.vst || run.vstAttaching) || !run.g) continue;
          try { run.g.makeup.disconnect(); } catch {} run.g.makeup.connect(run.g.pan);
          this.detach(run); n++;
        }
        if (n) this.app.banner('vst', `VST host stopped: ${n} cue${n > 1 ? 's' : ''} switched to dry (no plug-ins)`);
        if (this.app.inspector.tab === 'vst') this.app.inspector.render();
      }
    }

    key(cue, slot) { return `${cue.id}/${slot.id}`; }
    active(cue) { return !!(cue.vst && cue.vst.slots.length && this.status.available); }

    // Make sure every slot of a cue is instantiated in the host (restoring saved state).
    async ensure(cue) {
      if (!this.active(cue)) return;
      for (const slot of cue.vst.slots) {
        const k = this.key(cue, slot);
        if (this.loaded.has(k)) continue;
        this.loaded.set(k, { ok: false, name: slot.name, loading: true });
        const r = await sp.vstCmd({ cmd: 'load', chain: cue.id, slot: slot.id, path: slot.path, uid: slot.uid, state: slot.state || null });
        this.loaded.set(k, r && r.ok ? { ok: true, name: r.name || slot.name, latency: r.latency || 0 } : { ok: false, name: slot.name, error: (r && r.error) || 'failed to load' });
      }
      await this.syncChain(cue);
    }
    syncChain(cue) {
      if (this.app.link) this.app.pb('show:patch', { changes: [{ id: cue.id, props: { vst: cue.vst } }] }); // the playback replica needs the chain too
      return sp.vstCmd({ cmd: 'chain', chain: cue.id, bypass: !!cue.vst.bypass, order: cue.vst.slots.map(s => s.id), slotBypass: Object.fromEntries(cue.vst.slots.map(s => [s.id, !!s.bypass])) });
    }
    async loadShow() {
      this.loaded.clear();
      await sp.vstCmd({ cmd: 'disposeAll' });
      if (!this.status.available) return;
      const cues = []; M.walk(this.app.show.cues, c => { if (c.vst && c.vst.slots.length) cues.push(c); });
      for (const c of cues) await this.ensure(c);
    }
    // Pull plugin state from the host into the show before saving.
    async collectStates() {
      if (!this.status.available) return;
      const cues = []; M.walk(this.app.show.cues, c => { if (c.vst && c.vst.slots.length) cues.push(c); });
      for (const c of cues) for (const s of c.vst.slots) {
        if (!(this.loaded.get(this.key(c, s)) || {}).ok) continue;
        const r = await sp.vstCmd({ cmd: 'getState', chain: c.id, slot: s.id });
        if (r && r.ok) s.state = { comp: r.comp, ctrl: r.ctrl };
      }
    }

    async addPlugin(cue, plug) {
      const slot = { id: M.newId(), path: plug.path, uid: plug.uid, name: plug.name, vendor: plug.vendor, bypass: false, state: null };
      cue.vst.slots.push(slot);
      this.app.markDirty();
      await this.ensure(cue);
      const st = this.loaded.get(this.key(cue, slot));
      if (st && !st.ok) this.app.toast(`Could not load ${plug.name}: ${st.error}`, 'error');
    }
    async removeSlot(cue, slot) {
      cue.vst.slots = cue.vst.slots.filter(s => s !== slot);
      this.loaded.delete(this.key(cue, slot));
      await sp.vstCmd({ cmd: 'remove', chain: cue.id, slot: slot.id });
      await this.syncChain(cue);
      this.app.markDirty();
    }
    async move(cue, slot, dir) {
      const a = cue.vst.slots, i = a.indexOf(slot), j = i + dir;
      if (j < 0 || j >= a.length) return;
      [a[i], a[j]] = [a[j], a[i]];
      await this.syncChain(cue);
      this.app.markDirty();
    }
    async openEditor(cue, slot) {
      await this.ensure(cue);
      const r = await sp.vstCmd({ cmd: 'edit', chain: cue.id, slot: slot.id, title: `${slot.name} — Cue ${cue.number || ''} ${cue.name}` });
      if (r && !r.ok) this.app.toast(`${slot.name}: ${r.error}`, 'error');
    }

    // ---------- audio insert ----------
    // Called by the engine when a cue with a VST chain starts. Rewires makeup -> insert -> pan.
    async attach(run, g, win) {
      const cue = run.cue;
      if (!this.active(cue)) return;
      const ctx = g.ctx, gen = this.hostGen || 0;
      run.vstAttaching = true;
      try {
        await this.ensure(cue);
        if (!ctx.__spVstReady) ctx.__spVstReady = ctx.audioWorklet.addModule(WORKLET_URL);
        await ctx.__spVstReady;
        if (run.g !== g) return; // the cue stopped meanwhile
        await sp.vstCmd({ cmd: 'prepare', chain: cue.id, sampleRate: ctx.sampleRate });
        const prefill = this.app.show.settings.vstBuffer || 2048;
        const Node = win.AudioWorkletNode;
        const node = new Node(ctx, 'sp-vst-insert', {
          numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [2],
          channelCount: 2, channelCountMode: 'explicit', channelInterpretation: 'speakers',
          processorOptions: { block: 256, prefill },
        });
        const req = ++this.portSeq;
        const portP = new Promise(res => this.pendingPorts.set(req, res));
        sp.vstOpenPort({ req, chain: cue.id });
        const { port, portId } = await portP;
        if (run.g !== g || (this.hostGen || 0) !== gen) { port.close(); sp.vstClosePort(portId); return; } // stopped, or host exited meanwhile (already dry)
        node.port.postMessage({ type: 'link', port }, [port]);
        node.port.onmessage = (e) => {
          if (e.data.type === 'underrun' && e.data.count % 20 === 1) console.warn('VST insert underrun', cue.name, e.data.count);
          if (e.data.type === 'error') console.error('VST insert', cue.name, e.data.message);
        };
        node.onprocessorerror = (e) => console.error('VST insert processor error', e);
        g.makeup.disconnect();
        g.makeup.connect(node);
        node.connect(g.pan);
        run.vst = { node, portId };
        run.vstLatency = (prefill + 256) / ctx.sampleRate;
      } catch (e) {
        console.error(e);
        this.app.toast(`VST chain for "${cue.name}" unavailable: ${e.message} — playing without plug-ins`, 'error');
        if (run.g === g) { try { g.makeup.disconnect(); } catch {} g.makeup.connect(g.pan); }
      } finally { run.vstAttaching = false; }
    }
    detach(run) {
      if (!run.vst) return;
      try { run.vst.node.port.postMessage({ type: 'close' }); run.vst.node.disconnect(); } catch {}
      sp.vstClosePort(run.vst.portId);
      run.vst = null;
    }

    // ---------- inspector panel ----------
    panel(cue, rerender) {
      const app = this.app, st = this.status;
      const outer = h('div', { class: 'vst-cols' });
      const wrap = h('div', { class: 'vst-panel' });
      outer.append(wrap, this.browser(cue, rerender));
      const chainBypass = h('button', { class: 'tgl big' + (cue.vst.bypass ? ' on danger' : ''), title: 'Bypass the whole VST chain for this cue' }, cue.vst.bypass ? 'CHAIN BYPASSED' : 'Bypass chain');
      chainBypass.addEventListener('click', async () => { cue.vst.bypass = !cue.vst.bypass; app.markDirty(); await this.syncChain(cue); rerender(); });
      wrap.append(h('div', { class: 'vst-head' }, h('span', { class: 'vst-title' }, 'Stereo VST3 insert chain'), h('span', { class: 'grow' }), chainBypass));

      const list = h('div', { class: 'vst-list' + (cue.vst.bypass ? ' bypassed' : '') });
      if (!cue.vst.slots.length) list.append(h('div', { class: 'ins-hint' }, st.available
        ? 'No plugins on this cue. Inserts run after the built-in Audio Effects, before pan and fader.'
        : `VST host not available: ${st.reason || 'unknown'}`));
      cue.vst.slots.forEach((slot, i) => {
        const ls = this.loaded.get(this.key(cue, slot)) || {};
        const byp = h('button', { class: 'tgl' + (slot.bypass ? ' on danger' : ''), title: 'Bypass this plugin' }, slot.bypass ? 'BYPASSED' : 'Bypass');
        byp.addEventListener('click', async () => { slot.bypass = !slot.bypass; app.markDirty(); await this.syncChain(cue); rerender(); });
        list.append(h('div', { class: 'vst-slot' + (slot.bypass ? ' bypassed' : '') + (ls.error ? ' err' : '') },
          h('span', { class: 'vst-n' }, String(i + 1)),
          h('span', { class: 'vst-name', title: slot.path }, slot.name, h('small', {}, slot.vendor || '')),
          h('span', { class: 'vst-st' }, ls.error ? `⚠ ${ls.error}` : ls.loading ? 'loading…' : ls.ok ? (ls.latency ? `${ls.latency} smp` : 'ready') : (st.available ? 'not loaded' : '')),
          byp,
          h('button', { class: 'btn', disabled: !ls.ok, onclick: () => this.openEditor(cue, slot) }, Icon.label('sliders', 'Edit')),
          h('button', { class: 'btn', disabled: i === 0, title: 'Move up', onclick: async () => { await this.move(cue, slot, -1); rerender(); } }, '↑'),
          h('button', { class: 'btn', disabled: i === cue.vst.slots.length - 1, title: 'Move down', onclick: async () => { await this.move(cue, slot, 1); rerender(); } }, '↓'),
          h('button', { class: 'btn', title: 'Remove', onclick: async () => { await this.removeSlot(cue, slot); rerender(); } }, Icon('x', 13))));
      });
      wrap.append(list);
      const lat = ((app.show.settings.vstBuffer || 2048) + 256) / 48000 * 1000;
      wrap.append(h('div', { class: 'vst-foot' }, st.available
        ? `Added latency ≈ ${Math.round(lat)} ms (Settings › Audio › VST buffer) · plug-in settings are saved in the show`
        : ''));
      return outer;
    }

    // Plug-in browser: All / ★ Favorites tabs, search, add to the chain. Favorites are kept per computer.
    favKey(p) { return `${p.uid}|${p.path}`; }
    isFav(p) { return (this.status.favorites || []).includes(this.favKey(p)); }
    async toggleFav(p) {
      const favs = new Set(this.status.favorites || []);
      const k = this.favKey(p);
      favs.has(k) ? favs.delete(k) : favs.add(k);
      this.status.favorites = await sp.vstSetFavorites([...favs]);
    }
    browser(cue, rerender) {
      const app = this.app, st = this.status;
      this.bTab = this.bTab || 'all';
      this.bSearch = this.bSearch || '';
      const nFav = this.plugins.filter(p => this.isFav(p)).length;
      const list = h('div', { class: 'vst-blist' });
      const drawList = () => {
        list.innerHTML = '';
        const q = this.bSearch.trim().toLowerCase();
        const items = this.plugins.filter(p => (this.bTab === 'all' || this.isFav(p)) && (!q || `${p.name} ${p.vendor} ${p.sub || ''}`.toLowerCase().includes(q)));
        if (!st.available) list.append(h('div', { class: 'ins-hint' }, `VST host not available: ${st.reason || ''}`));
        else if (!items.length) list.append(h('div', { class: 'ins-hint' }, this.bTab === 'fav' && !nFav ? 'No favourites yet — click ☆ next to a plug-in to add it.' : this.plugins.length ? 'No match.' : 'No plug-ins found — add folders, then Rescan.'));
        for (const p of items) {
          const fav = this.isFav(p);
          const star = h('button', { class: 'vst-star' + (fav ? ' on' : ''), title: fav ? 'Remove from favourites' : 'Add to favourites' }, fav ? '★' : '☆');
          star.addEventListener('click', async (e) => { e.stopPropagation(); await this.toggleFav(p); rerender(); });
          const row = h('div', { class: 'vst-brow', title: `${p.path}\nDouble-click to add to the chain` },
            star, h('span', { class: 'vst-name' }, p.name, h('small', {}, p.vendor || '')),
            h('button', { class: 'btn', onclick: async () => { await this.addPlugin(cue, p); rerender(); } }, '+ Add'));
          row.addEventListener('dblclick', async () => { await this.addPlugin(cue, p); rerender(); });
          list.append(row);
        }
      };
      const tab = (k, label) => h('button', { class: 'vst-btab' + (this.bTab === k ? ' active' : ''), onclick: () => { this.bTab = k; rerender(); } }, label);
      const search = h('input', { type: 'search', placeholder: 'Search plug-ins…', value: this.bSearch });
      search.addEventListener('input', () => { this.bSearch = search.value; drawList(); });
      search.addEventListener('keydown', (e) => e.stopPropagation());
      drawList();
      return h('div', { class: 'vst-browser' },
        h('div', { class: 'vst-bhead' }, tab('all', `All (${this.plugins.length})`), tab('fav', `★ Favourites (${nFav})`), search,
          h('button', { class: 'btn', title: 'Rescan plug-in folders', disabled: !st.available, onclick: async () => { await this.rescan(); rerender(); } }, Icon('refresh', 14)),
          h('button', { class: 'btn', title: 'Plug-in folders', onclick: () => app.openSettings('audio') }, Icon('folder', 14))),
        list);
    }
  }

  VstHost.WORKLET_URL = WORKLET_URL;
  window.VstHost = VstHost;
})();
