// OSC feedback values (/showplayer/...) from an engine.state() snapshot. Step 4 of docs/process-split.md: in split mode the
// playback window sends them, so Companion's buttons stay live while the UI is down or reloading. Pure: no DOM, no IPC.
(function () {
  const M = window.Model;
  const SKIP = ['start', 'stop', 'pause', 'goto', 'devamp', 'memo', 'midi', 'network', 'arm', 'disarm', 'load', 'retarget', 'reset']; // cue types that are never "the active cue"

  class Feedback {
    constructor() { this.cache = {}; this.lastFull = 0; }
    // snap: engine.state() (runs with tm / at / adv), playheadCue: the cue under the playhead or null, black: bool,
    // t: seconds on the snapshot's clock, wall: Date.now(). Returns the [address, value] pairs that changed
    // (all of them every 5 s, so a feedback host that restarted catches up).
    messages(snap, playheadCue, black, t, wall = Date.now()) {
      const runs = snap.runs, ph = playheadCue;
      const feat = runs.filter(r => r.state !== 'stopping' && !SKIP.includes(r.type)).sort((a, b) => b.startedAt - a.startedAt)[0];
      const tm = feat ? Engine.view(feat, t) : null;
      const vals = {
        '/showplayer/playhead/number': ph ? ph.number : '',
        '/showplayer/playhead/name': ph ? ph.name : '',
        '/showplayer/active/number': feat ? feat.number : '',
        '/showplayer/active/name': feat ? feat.name : '',
        '/showplayer/active/elapsed': tm ? M.fmtTime(tm.elapsed, false) : '',
        '/showplayer/active/remaining': tm && isFinite(tm.remaining) ? M.fmtTime(Math.max(0, tm.remaining), false) : '',
        '/showplayer/active/count': runs.length,
        '/showplayer/state': runs.some(r => r.state === 'paused') ? 'paused' : runs.length ? 'playing' : 'idle',
        '/showplayer/blackout': black ? 1 : 0,
      };
      const force = !this.lastFull || wall - this.lastFull > 5000;
      if (force) this.lastFull = wall;
      const msgs = [];
      for (const [k, v] of Object.entries(vals)) if (force || this.cache[k] !== v) { this.cache[k] = v; msgs.push([k, v]); }
      return msgs;
    }
  }
  window.Feedback = Feedback;
})();
