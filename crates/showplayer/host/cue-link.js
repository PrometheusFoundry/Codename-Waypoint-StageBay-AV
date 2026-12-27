// StageBay's cue list starts media here. The Cues page sends { stagebayMedia: { op, id, cue } } to this page (through
// media-server-slot.js); the playback engine then plays it like a cue of its own list. The cue is put in the replica
// under a stable id (`sb-<id>`), so a second start replaces the first and the operator page's own list is untouched.
(function () {
  'use strict';
  const idOf = (id) => `sb-${id}`;
  const app = () => window.playback;

  // A film with several sound tracks: Chromium plays only the first, so another one is played from a converted copy
  // (picture copied, the chosen sound encoded), made once next to the film in "StageBay Converted" and reused after.
  // Whatever goes wrong is told to the page and the cue plays with the first track: never silent, never a guess.
  const pending = new Map(); // cue id -> the start that waits for its copy, so a stop or a newer start cancels it
  const say = (text) => { try { parent.postMessage({ stagebayMediaNote: { text } }, '*'); } catch (err) { console.error('stagebay cue link:', err); } };
  const dirOf = (f) => f.slice(0, Math.max(f.lastIndexOf('/'), f.lastIndexOf('\\')));
  const baseOf = (f) => f.slice(Math.max(f.lastIndexOf('/'), f.lastIndexOf('\\')) + 1).replace(/\.[^.]+$/, '');
  async function trackCopy(file, n) {
    const sp = window.sp;
    if (!sp || !sp.mediaProbe || !sp.mediaConvert || !sp.mediaExists) { say('Sound track: FFmpeg is not available, playing track 1.'); return null; }
    const info = await sp.mediaProbe(file);
    const a = info && info.ok && (info.audioTracks || [])[n], v = info && info.video;
    if (!a || !v) { say(`Sound track ${n + 1} not found in this film, playing track 1.`); return null; }
    if (!['h264', 'hevc', 'vp9', 'av1'].includes(v.codec)) { say('Sound track: this picture format needs Media Tools first, playing track 1.'); return null; }
    const sep = file.includes('\\') ? '\\' : '/', dir = dirOf(file);
    const out = `${dir}${sep}StageBay Converted${sep}${baseOf(file)}-sound${n + 1}.mp4`;
    if (await sp.mediaExists(out)) return out;
    say(`Making a copy with sound track ${n + 1}…`);
    const r = await sp.mediaConvert({ input: file, output: out, video: 'copy', vcodec: v.codec, audio: 'encode', sampleRate: a.sampleRate || null, height: v.height, duration: info.duration, vIndex: v.index, aIndex: a.index, sar: v.sar || 1 });
    if (!r || !r.ok) { say(`Sound track ${n + 1}: the copy failed (${(r && r.error) || 'unknown'}), playing track 1.`); return null; }
    say('');
    return r.output;
  }

  async function run(id, props) {
    const n = Number(props.props && props.props.soundTrack) || 0;
    if (props.type === 'video' && n > 0 && props.props.file) {
      const token = {};
      pending.set(id, token);
      let out = null;
      try { out = await trackCopy(props.props.file, n); } catch (err) { console.error('stagebay cue link:', err); say(`Sound track ${n + 1}: ${err}, playing track 1.`); }
      if (pending.get(id) !== token) return false; // stopped or started again meanwhile
      pending.delete(id);
      props = { ...props, props: { ...props.props, file: out || props.props.file } };
    } else pending.delete(id);
    return start(id, props);
  }

  function start(id, props) {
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
    pending.delete(id);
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

  // The size of a picture as it shows (what a crop in pixels is counted on): the page asks, the answer goes back to it.
  // Sample aspect ratio and a turned picture are counted, as the player's own Media Tools do.
  async function probe(file) {
    if (!file || !window.sp || !window.sp.mediaProbe) return;
    let info = null;
    try { info = await window.sp.mediaProbe(file); } catch (err) { console.error('stagebay cue link:', err); }
    const v = info && info.ok && info.video;
    const w = v ? Number(v.width) * (Number(v.sar) || 1) : 0, h = v ? Number(v.height) : 0;
    const turned = v && Math.abs(Number(v.rotation) || 0) % 180 === 90;
    const out = v && w > 0 && h > 0 ? { file, width: Math.round(turned ? h : w), height: Math.round(turned ? w : h) } : { file, width: 0, height: 0 };
    out.tracks = ((info && info.ok && info.audioTracks) || []).map((t, i) => `${i + 1}: ${t.title || t.language || t.codec || '?'}${t.channels ? ` (${t.channels} ch)` : ''}`);
    try { parent.postMessage({ stagebayMediaInfo: out }, '*'); } catch (err) { console.error('stagebay cue link:', err); }
  }

  window.addEventListener('message', (e) => {
    const m = e.data && e.data.stagebayMedia;
    if (!m || e.source !== parent) return;
    try {
      if (m.op === 'run') run(m.id, m.cue);
      else if (m.op === 'update') update(m.id, m.cue);
      else if (m.op === 'probe') probe(m.file);
      else if (m.op === 'stop') stop(m.id, m.fade);
      else if (m.op === 'pause' || m.op === 'resume') hold(m.op, m.id);
      else if (m.op === 'stopAll' && app()) app().pbc.exec({ op: 'panic' });
    } catch (err) { console.error('stagebay cue link:', err); }
  });
})();
