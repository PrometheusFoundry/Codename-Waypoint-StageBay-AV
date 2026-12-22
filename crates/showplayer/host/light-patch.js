// Light cues may name the fixtures of the open StageBay project (its Cues page). The show's own patch still works and
// goes first, so a show made in Flashback lights the same lamps as before. Loaded after patch.js and lightui.js.
(function () {
  'use strict';
  const P = window.LightPatch, own = { ...P }, lc = (s) => String(s || '').trim().toLowerCase();
  let project = [], asked = 0;
  (async function read() {
    const n = ++asked;
    try { const l = await sp.patchGet(); if (n === asked) project = own.normalize(l); } catch (e) { sp.log('ERROR', `StageBay's lighting patch could not be read: ${e.message}`); }
    if (window.app && app.lightDash) app.lightDash.update();
    if (!read.listening) { read.listening = true; sp.on('patch:changed', read); read(); }
  })();

  const twice = (f) => project.filter((x) => lc(x.name) === lc(f.name)).length > 1;
  const shared = (list) => { const mine = new Set(own.normalize(list).map((f) => lc(f.name))); return project.filter((f) => !mine.has(lc(f.name))); };
  const merged = (list) => [...own.normalize(list), ...shared(list)];
  const lamp = (f) => JSON.stringify([f.protocol, f.universe, f.host, f.address, f.attrs.map(lc)]);

  P.resolve = (text, patch, dflt) => {
    // A name used twice in the project is refused, as on the Cues page: address 0 is a fault patch.js reports.
    const r = own.resolve(text, merged(patch).map((f) => (project.includes(f) && twice(f) ? { ...f, address: 0 } : f)), dflt);
    if (r.error) r.error = r.error.replace('(Show › Lighting Patch)', '(Show › Lighting Patch, or the Cues page of StageBay)');
    return r;
  };
  P.validate = (list) => {
    const out = own.validate(list);
    for (const f of own.normalize(list)) {
      const other = project.find((x) => f.name && lc(x.name) === lc(f.name));
      if (other && lamp(other) !== lamp(f)) out.push({ level: 'warn', id: f.id, text: `${f.name}: StageBay's Cues page has another fixture with this name. This show uses its own.` });
    }
    return out;
  };

  if (!window.LightUi) return;
  const U = LightUi.prototype, openPatch = U.openPatch, drawDash = U.drawDash;
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
  U.openPatch = function () {
    openPatch.call(this);
    const body = document.querySelector('.mbody.lightpatch'), box = el('div', 'lp-stagebay');
    box.append(el('b', '', 'From the open StageBay project'), el('p', 'dim', project.length ? 'Light cues can use these names too. Change them on the Cues page of StageBay.' : 'No fixtures there. Those you add on the Cues page of StageBay can be used here by name.'));
    const used = shared(this.fixtures);
    for (const f of project) {
      const row = el('div', 'lp-row');
      row.style.gridTemplateColumns = '1.2fr 60px 60px 1.1fr 50px 1.6fr 150px';
      row.append(...[f.name, f.protocol === 'artnet' ? 'Art-Net' : 'sACN', f.universe, f.host || '(multicast / broadcast)', f.address, f.attrs.join(', '), twice(f) ? 'name used twice' : used.includes(f) ? '' : 'this show uses its own'].map((t) => el('span', '', t)));
      box.append(row);
    }
    body.insertBefore(box, body.lastElementChild);
  };
  // The dashboard lists the lamps of both patches.
  U.drawDash = function (body) {
    Object.defineProperty(this, 'fixtures', { value: merged(this.app.show.settings.lightPatch), configurable: true });
    try { drawDash.call(this, body); } finally { delete this.fixtures; }
  };
})();
