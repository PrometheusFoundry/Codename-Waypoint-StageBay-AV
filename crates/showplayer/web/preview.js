// Output preview: live thumbnails of the open video outputs on the control screen, so colour / effect
// changes can be checked without looking at the projector. Each thumbnail is a capture of the output
// window itself (the same GPU window capture as screen sharing): it shows exactly what's on the output —
// effects, blend, text, corner pin, Video Black — without decoding the media a second time.
// OFF = every capture is stopped and the elements removed: nothing runs.
(function () {
  const FPS = 15, WIDTH = 480;

  class OutputPreview {
    constructor(app) {
      this.app = app;
      this.on = false;
      this.items = new Map(); // outputId -> { el, video, stream }
      this.box = document.getElementById('previewBox');
    }
    toggle() { this.set(!this.on); }
    set(on) {
      this.on = on;
      document.getElementById('sbPreview').classList.toggle('on', on);
      if (on) {
        // The preview lives at the top of the right-hand panel: make sure it's visible.
        const ap = document.getElementById('activePanel');
        if (ap.classList.contains('hidden')) document.getElementById('sbActive').click();
        this.box.classList.remove('hidden');
        if (!this.app.show.settings.outputs.some(o => this.app.outputs.isOpen(o.id))) this.app.toast('Preview: no output is open yet — it appears as soon as one opens.');
        this.refresh();
      } else {
        for (const id of [...this.items.keys()]) this.drop(id);
        this.box.classList.add('hidden');
        this.box.innerHTML = '';
      }
    }
    drop(id) {
      const it = this.items.get(id);
      if (!it) return;
      this.items.delete(id);
      if (it.stream) it.stream.getTracks().forEach(t => t.stop());
      it.video.srcObject = null;
      it.el.remove();
    }
    // Called when outputs open / close (and when the preview is turned on).
    async refresh() {
      if (!this.on) return;
      const app = this.app, outs = app.show.settings.outputs;
      for (const id of [...this.items.keys()]) if (!app.outputs.isOpen(id) || !outs.some(o => o.id === id)) this.drop(id);
      for (const def of outs) {
        if (!app.outputs.isOpen(def.id) || this.items.has(def.id)) continue;
        const el = document.createElement('div'); el.className = 'pv-item';
        const label = document.createElement('div'); label.className = 'pv-label'; label.textContent = def.name;
        const video = document.createElement('video'); video.muted = true; video.autoplay = true; video.playsInline = true;
        el.append(label, video);
        el.title = `${def.name} — live preview (click to identify on the output)`;
        el.addEventListener('click', () => app.outputs.identify());
        this.box.append(el);
        const it = { el, video, stream: null };
        this.items.set(def.id, it);
        try {
          const sourceId = await sp.outputSourceId('out:' + def.id);
          if (!sourceId) throw new Error('window not found');
          const stream = await navigator.mediaDevices.getDisplayMedia({ audio: false, video: { width: { max: WIDTH }, height: { max: Math.round(WIDTH * 9 / 16) }, frameRate: { max: FPS } } });
          if (this.items.get(def.id) !== it) { stream.getTracks().forEach(t => t.stop()); continue; } // turned off meanwhile
          it.stream = stream;
          video.srcObject = stream;
        } catch (e) {
          label.textContent = `${def.name} — preview unavailable (${e.message})`;
        }
      }
    }
  }

  window.OutputPreview = OutputPreview;
})();
