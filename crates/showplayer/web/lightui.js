// Lighting patch editor and dashboard (stage 9d). The patch lives in show.settings.lightPatch (saved with the show, sent to the playback window with the other settings).
// The dashboard is read-only: it shows what the playback window is holding on each universe (fed by its 'lights' event, 4 times a second at most). It sends nothing.
(function () {
  const P = window.LightPatch;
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
  const PRESETS = { Dimmer: ['Dimmer'], RGB: ['Red', 'Green', 'Blue'], RGBW: ['Red', 'Green', 'Blue', 'White'], 'Dimmer + RGB': ['Dimmer', 'Red', 'Green', 'Blue'] };
  const pct = (v) => Math.round(v * 100 / 255) + '%';
  const where = (u) => `${u.protocol === 'artnet' ? 'Art-Net' : 'sACN'} ${u.universe}${u.host ? ' → ' + u.host : ''}`;

  class LightUi {
    constructor(app) { this.app = app; }
    get fixtures() { return this.app.show.settings.lightPatch || []; }
    set fixtures(v) { this.app.show.settings.lightPatch = v; this.app.markDirty(); }

    // ---------- patch editor ----------
    openPatch() {
      const app = this.app; app.show.settings.lightPatch = P.normalize(app.show.settings.lightPatch);
      const problems = h('div', { class: 'lp-problems' }), rows = h('div', { class: 'lp-rows' });
      const check = () => {
        problems.innerHTML = ''; const list = P.validate(this.fixtures);
        problems.append(...(list.length ? list.map(p => h('div', { class: 'lp-prob ' + p.level }, (p.level === 'bad' ? '✕ ' : '! ') + p.text)) : [h('div', { class: 'lp-prob ok' }, this.fixtures.length ? '✓ The patch is consistent' : 'No fixtures yet. Add one, then use its name in a Light cue: "Front Wash"=full')]));
      };
      const edit = (f, k, v) => { f[k] = v; app.markDirty(); check(); };
      const draw = () => {
        rows.innerHTML = '';
        rows.append(h('div', { class: 'lp-row head' }, h('span', {}, 'Name'), h('span', {}, 'Protocol'), h('span', {}, 'Universe'), h('span', {}, 'Send to'), h('span', {}, 'Address'), h('span', {}, 'Channels (attributes)'), h('span')));
        for (const f of this.fixtures) {
          const sel = h('select', { onchange: (e) => edit(f, 'protocol', e.target.value) }, h('option', { value: 'sacn' }, 'sACN'), h('option', { value: 'artnet' }, 'Art-Net')); sel.value = f.protocol;
          const preset = h('select', { title: 'Fill the channel names from a common shape', onchange: (e) => { if (e.target.value) { f.attrs = PRESETS[e.target.value].slice(); app.markDirty(); draw(); check(); } } }, h('option', { value: '' }, 'Preset…'), ...Object.keys(PRESETS).map(k => h('option', { value: k }, k)));
          rows.append(h('div', { class: 'lp-row' },
            h('input', { value: f.name, placeholder: 'Front Wash', onchange: (e) => edit(f, 'name', e.target.value.trim()) }), sel,
            h('input', { type: 'number', min: 0, max: 63999, step: 1, value: f.universe, onchange: (e) => edit(f, 'universe', Math.round(+e.target.value) || 0) }),
            h('input', { value: f.host, placeholder: '(multicast / broadcast)', onchange: (e) => edit(f, 'host', e.target.value.trim()) }),
            h('input', { type: 'number', min: 1, max: 512, step: 1, value: f.address, onchange: (e) => edit(f, 'address', Math.round(+e.target.value) || 0) }),
            h('span', { class: 'lp-attrs' }, h('input', { value: f.attrs.join(', '), placeholder: 'Red, Green, Blue', onchange: (e) => edit(f, 'attrs', e.target.value.split(',').map(s => s.trim()).filter(Boolean)) }), preset),
            h('button', { class: 'sbtn', title: 'Remove this fixture (cues that name it will be flagged)', onclick: () => { this.fixtures = this.fixtures.filter(x => x !== f); draw(); check(); } }, '✕')));
        }
      };
      const add = () => { // next free address after the last fixture on the same universe, so a new row is usually already valid
        const last = this.fixtures[this.fixtures.length - 1], u = last ? last.universe : 1, host = last ? last.host : '', protocol = last ? last.protocol : 'sacn';
        let addr = 1; for (const f of this.fixtures) if (f.universe === u && f.host === host && f.protocol === protocol) addr = Math.max(addr, f.address + f.attrs.length);
        const n = this.fixtures.length + 1; let id = 'fx' + n; while (this.fixtures.some(f => f.id === id)) id += 'x';
        this.fixtures = [...this.fixtures, { id, name: 'Fixture ' + n, protocol, universe: u, host, address: Math.min(addr, 512), attrs: ['Dimmer'] }]; draw(); check();
      };
      const body = h('div', { class: 'mbody lightpatch' },
        h('p', { class: 'dim', style: 'margin:0' }, 'Name the lights once, then write them by name in a Light cue: "Front Wash"=full  "Front Wash".Red=50%  Spot=75%. Names with spaces go in double quotes. Plain channel numbers still work.'),
        rows, h('div', {}, h('button', { class: 'sbtn', onclick: add }, '+ Add fixture')), problems,
        h('p', { class: 'dim', style: 'margin:0;font-size:11.5px' }, 'The patch only names channels. Nothing is sent until a Light cue runs. Real-lamp behaviour: NOT RUN (sandbox-tested only).'));
      app.openModal('Lighting patch', body); draw(); check();
    }

    // ---------- dashboard ----------
    openDash() {
      const app = this.app, body = h('div', { class: 'mbody lightdash' });
      this.dash = { body, update: () => this.drawDash(body) };
      app.lightDash = this.dash;
      app.openModal('Lighting dashboard', body); this.drawDash(body);
    }
    drawDash(body) {
      if (!body.isConnected) { if (this.app.lightDash === this.dash) this.app.lightDash = null; return; }
      const snap = this.app.lightSnap, fx = this.fixtures, unis = (snap && snap.universes) || [];
      body.innerHTML = '';
      body.append(h('div', { class: 'ld-head' }, h('span', { class: 'dim' }, unis.length ? `${unis.length} universe${unis.length > 1 ? 's' : ''} held by the playback window` : 'No light cue has run yet, so nothing is being held or sent.'),
        h('button', { class: 'sbtn', onclick: () => this.openPatch() }, 'Edit patch…')));
      if (snap && snap.err) body.append(h('div', { class: 'lp-prob bad' }, '✕ Last send problem: ' + snap.err));
      // Patched universes that no cue has touched yet are listed too, at zero, so the patch can be checked before the show.
      const all = unis.map(u => ({ ...u })); for (const f of fx) if (!all.some(u => u.protocol === f.protocol && u.universe === f.universe && u.host === f.host)) all.push({ protocol: f.protocol, universe: f.universe, host: f.host, levels: [], fading: false, idle: true });
      for (const u of all) {
        const card = h('div', { class: 'ld-uni' }), mine = fx.filter(f => f.protocol === u.protocol && f.universe === u.universe && f.host === u.host);
        card.append(h('div', { class: 'ld-uhead' }, h('b', {}, where(u)), u.fading ? h('span', { class: 'ld-fade' }, 'fading') : u.idle ? h('span', { class: 'dim' }, 'patched, not used yet') : h('span', { class: 'dim' }, 'holding')));
        for (const f of mine) {
          const row = h('div', { class: 'ld-fx' }, h('span', { class: 'ld-name' }, f.name || '(unnamed)'), h('span', { class: 'dim ld-addr' }, `ch ${f.address}${f.attrs.length > 1 ? '–' + (f.address + f.attrs.length - 1) : ''}`));
          const bars = h('span', { class: 'ld-bars' });
          f.attrs.forEach((a, i) => { const v = u.levels[f.address - 1 + i] || 0; bars.append(h('span', { class: 'ld-attr', title: `${a} = ${v} (${pct(v)})` }, h('span', { class: 'ld-lab' }, a), h('span', { class: 'ld-bar' }, h('span', { style: `width:${v / 255 * 100}%` })), h('span', { class: 'ld-val' }, pct(v)))); });
          row.append(bars); card.append(row);
        }
        const loose = []; u.levels.forEach((v, i) => { if (v > 0 && !P.owner(fx, u, i + 1)) loose.push(`${i + 1}=${v}`); });
        if (loose.length) card.append(h('div', { class: 'ld-loose' }, h('span', { class: 'dim' }, 'Unpatched channels: '), loose.slice(0, 64).join('  ') + (loose.length > 64 ? `  … +${loose.length - 64} more` : '')));
        else if (!mine.length) card.append(h('div', { class: 'dim' }, 'All channels at 0.'));
        body.append(card);
      }
      body.append(h('p', { class: 'dim', style: 'margin:0;font-size:11.5px' }, 'Shows the levels the player is sending, not what a lamp is doing. Real-lamp check: NOT RUN.'));
    }
  }
  window.LightUi = LightUi;
})();
