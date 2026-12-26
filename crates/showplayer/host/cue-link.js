// StageBay's cue list starts media here. The Cues page sends { stagebayMedia: { op, id, cue } } to this page (through
// media-server-slot.js); the playback engine then plays it like a cue of its own list. The cue is put in the replica
// under a stable id (`sb-<id>`), so a second start replaces the first and the operator page's own list is untouched.
(function () {
  'use strict';
  const idOf = (id) => `sb-${id}`;
  const app = () => window.playback;

  function run(id, props) {
    const pb = app(), M = window.Model;
    if (!pb || !M) return false;
    const cid = idOf(id), list = pb.show.cues;
    const old = list.findIndex((c) => c.id === cid);
    if (old >= 0) { pb.pbc.exec({ op: 'stop', args: { id: cid } }); list.splice(old, 1); }
    const cue = M.createCue(props.type, { ...props.props, id: cid, name: props.props.name || `StageBay ${id}` });
    list.push(cue);
    return pb.pbc.exec({ op: 'fire', args: { id: cid, opts: { restart: true } } }) !== false;
  }

  function stop(id, fade) {
    const pb = app();
    if (pb) pb.pbc.exec({ op: 'stop', args: { id: idOf(id), fade: Number(fade) > 0 ? Number(fade) : 0 } });
  }

  // An edit of a cue that is playing: its fresh settings go over the running cue (what the player's own inspector does
  // with a cue it is playing). A cue that is not in the replica is left alone, and so is a changed file: that waits for the next GO.
  function update(id, props) {
    const pb = app(), M = window.Model;
    if (!pb || !M) return false;
    const cid = idOf(id), cue = pb.show.cues.find((c) => c.id === cid);
    if (!cue) return false;
    const fresh = M.createCue(props.type, { ...props.props, id: cid, name: cue.name });
    fresh.file = cue.file;
    Object.assign(cue, fresh);
    pb.pbc.exec({ op: 'liveUpdate', args: { id: cid } });
    return true;
  }

  // Pause or resume a cue this link started (a missing one is a quiet no-op in the player).
  function hold(op, id) {
    const pb = app();
    if (pb) pb.pbc.exec({ op, args: { id: idOf(id) } });
  }

  // The player's video outputs (id and name), so StageBay's cue inspector can offer them for each media. Sent to the
  // StageBay page when they change; media-server-slot.js keeps the last list in window.stagebayOutputs.
  let sentOutputs = '';
  function publishOutputs() {
    const pb = app();
    const list = pb && pb.show && pb.show.settings && Array.isArray(pb.show.settings.outputs)
      ? pb.show.settings.outputs.map((o) => ({ id: String(o.id), name: String(o.name || o.id) })) : null;
    if (!list) return;
    const sig = JSON.stringify(list);
    if (sig === sentOutputs) return;
    sentOutputs = sig;
    try { parent.postMessage({ stagebayOutputs: list }, '*'); } catch (err) { console.error('stagebay cue link:', err); }
  }
  setInterval(publishOutputs, 1500);

  window.addEventListener('message', (e) => {
    const m = e.data && e.data.stagebayMedia;
    if (!m || e.source !== parent) return;
    try {
      if (m.op === 'run') run(m.id, m.cue);
      else if (m.op === 'update') update(m.id, m.cue);
      else if (m.op === 'stop') stop(m.id, m.fade);
      else if (m.op === 'pause' || m.op === 'resume') hold(m.op, m.id);
      else if (m.op === 'stopAll' && app()) app().pbc.exec({ op: 'panic' });
    } catch (err) { console.error('stagebay cue link:', err); }
  });
})();
