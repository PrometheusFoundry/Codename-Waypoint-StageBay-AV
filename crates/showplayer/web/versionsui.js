// Versions and cue templates (stage 7b): windows for restoring an earlier save and for saving or inserting cue templates.
// Storage and name checks are in lib/versions.js (main process); this file only shows lists and asks.
(function () {
  const M = window.Model;
  class VersionsUI {
    constructor(app) { this.app = app; }
    key() { return { file: this.app.file || null, name: this.app.show.name }; }
    // Called after every successful save and before a restore. Never blocks or throws.
    async keep(label) { try { await sp.verSave({ ...this.key(), label, data: this.app.serialize() }); } catch {} }
    ask(title, text, initial, ok) {
      const inp = h('input', { type: 'text', value: initial || '', style: 'width:100%' });
      const go = () => { const v = inp.value.trim(); if (!v) return; this.app.closeModal(); ok(v); };
      inp.addEventListener('keydown', e => { if (e.key === 'Enter') go(); });
      this.app.openModal(title, h('div', { class: 'modal-body' }, h('p', { class: 'dim' }, text), inp, h('div', { style: 'margin-top:10px' }, h('button', { class: 'sbtn', onclick: go }, 'Save'))));
      setTimeout(() => inp.focus(), 0);
    }
    saveVersion() { this.ask('Save version', 'Keeps a copy of the show as it is now, with a name. Saves also keep a copy by themselves (the last 30).', '', async (name) => { await this.keep(name); this.app.toast(`Version "${name}" kept`, 'ok'); }); }
    async openList() {
      const r = await sp.verList(this.key()), body = h('div', { class: 'modal-body' });
      if (r.error || !r.list.length) body.append(h('p', { class: 'dim' }, r.error || 'No versions yet. Each save keeps one; Show > Save Version… keeps a named one.'));
      else for (const v of r.list) body.append(h('div', { class: 'row', style: 'display:flex;gap:10px;align-items:center;padding:4px 0' },
        h('span', { style: 'flex:1' }, `${new Date(v.at).toLocaleString()}  ·  ${v.label}  ·  ${Math.max(1, Math.round(v.bytes / 1024))} KB`),
        h('button', { class: 'sbtn', onclick: () => this.restore(v) }, 'Restore')));
      this.app.openModal('Versions', body);
    }
    async restore(v) {
      const app = this.app, r = await sp.verRead({ ...this.key(), id: v.id });
      if (r.error) { app.toast('Could not read that version', 'bad'); return; }
      await this.keep('Before restore');
      app.closeModal();
      await app.recover({ data: r.data, meta: { file: app.file, at: v.at } });
    }
    saveTemplate() {
      const sel = this.app.topLevelSelection();
      if (!sel.length) { this.app.toast('Select the cues to keep first'); return; }
      this.ask('Save as template', `Keeps ${sel.length} cue${sel.length > 1 ? 's' : ''} (and anything inside a group) to insert in any show. Media paths are kept as they are.`, sel[0].name || '', async (name) => {
        const r = await sp.tplSave({ name, cues: JSON.parse(JSON.stringify(sel)) });
        this.app.toast(r.error ? `Not saved: ${r.error}` : `Template "${name}" kept`, r.error ? 'bad' : 'ok');
      });
    }
    async openTemplates() {
      const app = this.app, list = await sp.tplList(), body = h('div', { class: 'modal-body' });
      if (!list.length) body.append(h('p', { class: 'dim' }, 'No templates yet. Select cues and use Edit > Save Selected Cues as Template…'));
      for (const t of list) body.append(h('div', { class: 'row', style: 'display:flex;gap:10px;align-items:center;padding:4px 0' }, h('span', { style: 'flex:1' }, t.name),
        h('button', { class: 'sbtn', onclick: async () => { const cues = await sp.tplRead(t.id); if (cues) this.insert(cues); } }, 'Insert'),
        h('button', { class: 'sbtn', onclick: async () => { await sp.tplDelete(t.id); this.openTemplates(); } }, 'Delete')));
      app.openModal('Templates', body);
    }
    insert(cues) {
      const app = this.app; let n = parseFloat(M.nextNumber(app.show.cues));
      const fresh = cues.map(c => { const k = app.cloneCue(c); M.walk([k], x => { if (x.number) x.number = String(n++); }); return k; });
      app.closeModal(); app.insertCues(fresh);
      M.walk(fresh, c => { if (c.vst && c.vst.slots && c.vst.slots.length) app.vst.ensure(c); });
      app.preloadLoops(fresh);
      app.toast(`Inserted ${fresh.length} cue${fresh.length > 1 ? 's' : ''}`, 'ok');
    }
  }
  window.VersionsUI = VersionsUI;
})();
