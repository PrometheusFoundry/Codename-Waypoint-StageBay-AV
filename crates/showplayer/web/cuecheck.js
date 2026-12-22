// Cue check (stage 7a): problems in the cues themselves, found without running anything. Used by the Pre-show check.
// Pure: show in, list of { level: 'bad' | 'warn' | 'info', id, text } out. 'bad' = the cue will not do its job, 'warn' = probably a mistake, 'info' = worth knowing.
(function () {
  const NEEDS_TARGET = { fade: 'fade', start: 'start', goto: 'go to', arm: 'arm', disarm: 'disarm', load: 'load', retarget: 'target', reset: 'reset' };
  const NEEDS_PORT = ['midi', 'midifile', 'timecode'];
  // ctx: { missing: Set of cue ids with a missing file, midiOn: bool (MIDI input switched on), midiOutputs: names or null when unknown, limit: max rows per kind }
  function check(show, ctx = {}) {
    const M = window.Model, out = [], cues = [];
    M.walk(show.cues || [], c => { cues.push(c); });
    const byId = new Map(cues.map(c => [c.id, c])), outputIds = new Set(((show.settings && show.settings.outputs) || []).map(o => o.id));
    const add = (level, c, text) => out.push({ level, id: c.id, text: `${c.number ? c.number + ' ' : ''}"${c.name || c.type}": ${text}` });
    const label = (c) => c.number || c.name || c.type;
    const nums = new Map(), keys = new Map();
    for (const c of cues) {
      const t = c.type;
      if (ctx.missing && ctx.missing.has(c.id)) add('bad', c, 'its media file is missing');
      if (NEEDS_TARGET[t]) {
        if (!c.target) add('bad', c, `no cue chosen to ${NEEDS_TARGET[t]}`);
        else if (!byId.has(c.target)) add('bad', c, 'its target cue no longer exists');
      }
      if (t === 'retarget' && c.newTarget && !byId.has(c.newTarget)) add('bad', c, 'the new target cue no longer exists');
      if ((t === 'video' || t === 'image' || t === 'text' || t === 'timer') && c.output && outputIds.size && !outputIds.has(c.output)) add('bad', c, 'its output is not in this show\'s output list');
      if (NEEDS_PORT.includes(t)) {
        if (!c.midiPort) add('warn', c, 'no MIDI port chosen, so it does nothing');
        else if (Array.isArray(ctx.midiOutputs) && !ctx.midiOutputs.includes(c.midiPort)) add('warn', c, `MIDI port "${c.midiPort}" is not connected`);
      }
      if (t === 'audio' && Array.isArray(c.slices) && c.slices.length) {
        const dur = c.duration || 0, plan = M.slicePlan(c, dur || 1e6);
        if (plan.slices.length < c.slices.length) add('warn', c, `${c.slices.length - plan.slices.length} slice(s) are empty or not valid and will be skipped`);
        if (c.slices.some((s, i) => s && s.loops === 0 && i < c.slices.length - 1)) add('warn', c, 'a slice set to repeat forever is not the last one, so it plays once');
        if ((c.rate || 1) !== 1 && c.holdPitch !== false) add('warn', c, 'slices need normal pitch (Hold pitch on at another speed plays the whole file)');
      }
      if (t === 'midifile' && !c.file) add('bad', c, 'no MIDI file chosen');
      if (t === 'script') {
        if (!String(c.scriptCode || '').trim()) add('warn', c, 'the script is empty');
        if (/\bimport\b/.test(String(c.scriptCode || ''))) add('bad', c, 'the script contains the word "import", which scripts cannot use');
        if (ctx.scriptsOn === false) add('info', c, 'script cues are off (Settings > OSC > Run script cues), so it will do nothing');
      }
      if (t === 'light') {
        const r = !window.LightPatch ? (window.LightChannels ? window.LightChannels.parse(c.lightChannels) : {}) : window.LightPatch.resolve(c.lightChannels, show.settings && show.settings.lightPatch, { protocol: c.lightProtocol === 'artnet' ? 'artnet' : 'sacn', universe: Math.round(+c.lightUniverse || 0), host: String(c.lightHost || '').trim() });
        if (r.error) add('bad', c, r.error);
        const u = Math.round(+c.lightUniverse);
        if (c.lightProtocol === 'artnet' ? !(u >= 0 && u <= 32767) : !(u >= 1 && u <= 63999)) add('bad', c, `universe ${c.lightUniverse} is out of range for ${c.lightProtocol === 'artnet' ? 'Art-Net (0 to 32767)' : 'sACN (1 to 63999)'}`);
      }
      if (t === 'network' && !String(c.netHost || '').trim()) add('warn', c, 'no host to send to');
      if (t === 'group' && !(c.children && c.children.length)) add('warn', c, 'the group is empty');
      if (c.midiTrigOn === true && ctx.midiOn === false) add('warn', c, 'starts on MIDI, but MIDI input is off (Settings > MIDI)');
      if (c.tcTrigOn === true) {
        if (ctx.midiOn === false) add('warn', c, 'starts on timecode, but MIDI input is off (Settings > MIDI)');
        if (!['24', '25', '29.97', '30'].some(r => window.Timecode && window.Timecode.parse(c.tcTrigAt, r))) add('bad', c, `timecode trigger "${c.tcTrigAt}" is not a valid time`);
      }
      if (c.wallClockOn === true && !/^\d{1,2}:\d{2}(:\d{2})?$/.test(String(c.wallClock || '').trim())) add('bad', c, `"Start at a time" has no valid time ("${c.wallClock || ''}")`);
      if (c.armed === false) add('info', c, 'is disarmed and will not play');
      if (c.number) { if (!nums.has(c.number)) nums.set(c.number, []); nums.get(c.number).push(c); }
      if (c.hotkey) { if (!keys.has(c.hotkey)) keys.set(c.hotkey, []); keys.get(c.hotkey).push(c); }
    }
    for (const [n, list] of nums) if (list.length > 1) for (const c of list) add('warn', c, `cue number ${n} is used ${list.length} times (OSC and Go To reach only one)`);
    for (const [k, list] of keys) if (list.length > 1) for (const c of list) add('warn', c, `hotkey ${k} is used ${list.length} times`);
    const lim = ctx.limit || 12, per = {}, kept = [];
    for (const r of out) { const key = r.level + r.text.replace(/^.*?": /, ''); per[key] = (per[key] || 0) + 1; if (per[key] <= lim) kept.push(r); }
    return kept.sort((a, b) => ({ bad: 0, warn: 1, info: 2 }[a.level] - { bad: 0, warn: 1, info: 2 }[b.level]));
  }
  window.CueCheck = { check };
})();
