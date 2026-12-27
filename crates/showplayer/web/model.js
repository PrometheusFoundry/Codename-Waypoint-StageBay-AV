// Cue types, defaults and tree helpers.
(function () {
  // Anything FFmpeg can read is accepted; files Chromium can't play natively are converted (Media Tools).
  const VIDEO_EXT = ['mp4', 'm4v', 'mov', 'webm', 'mkv', 'ogv', 'avi', 'mxf', 'wmv', 'mts', 'm2ts', 'ts', 'mpg', 'mpeg', 'flv', '3gp', 'hevc', 'h264', 'h265',
    '264', '265', 'qt', 'divx', 'xvid', 'asf', 'vob', 'm1v', 'm2v', 'mpe', 'mpv', 'm2p', 'm2t', 'mod', 'tod', 'trp', 'tp', 'dv', 'dif', 'f4v', '3g2', 'mjpg', 'mjpeg', 'ivf', 'obu', 'gxf', 'lxf', 'nut', 'y4m', 'rm', 'rmvb', 'wtv', 'dvr-ms', 'mk3d'];
  const AUDIO_EXT = ['mp3', 'wav', 'wave', 'bwf', 'aac', 'm4a', 'ogg', 'oga', 'flac', 'opus', 'aif', 'aiff', 'aifc', 'wma', 'caf', 'ac3', 'alac',
    'm4b', 'm4r', 'mp1', 'mp2', 'mpa', 'mka', 'weba', 'rf64', 'w64', 'eac3', 'ec3', 'dts', 'ape', 'wv', 'tta', 'au', 'snd', 'amr', 'dsf', 'dff'];
  const IMAGE_EXT = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'svg', 'avif', 'jpe', 'jfif', 'tif', 'tiff', 'tga', 'psd', 'jp2', 'dpx', 'exr', 'heic', 'heif'];

  // 'audio' combines the former Audio Levels and Audio Trim tabs.
  const ALL_TABS = ['basics', 'triggers', 'midi', 'net', 'mfile', 'tcout', 'timer', 'text', 'display', 'time', 'audio', 'afx', 'vst', 'vfx'];
  const TAB_LABELS = {
    basics: 'Basics', triggers: 'Triggers', midi: 'MIDI', net: 'Network', light: 'Lighting', script: 'Script', mfile: 'MIDI File', tcout: 'Timecode', timer: 'Timer', text: 'Text & Style', display: 'Display & Geometry', time: 'Time & Loops',
    audio: 'Audio', afx: 'Audio Effects', vst: 'VST3 Plugins', vfx: 'Video Effects',
    square: 'Square', cartgrid: 'Cart Settings',
  };

  const TYPES = {
    video:  { label: 'Video',  icon: 'video', tabs: ALL_TABS.filter(t => t !== 'timer' && t !== 'midi' && t !== 'net' && t !== 'mfile' && t !== 'tcout'), media: true, visual: true, audio: true },
    audio:  { label: 'Audio',  icon: 'audio', tabs: ['basics', 'triggers', 'time', 'audio', 'afx', 'vst'], media: true, audio: true },
    image:  { label: 'Image',  icon: 'image', tabs: ['basics', 'triggers', 'display', 'time', 'vfx'], visual: true, file: true },
    text:   { label: 'Text',   icon: 'text', tabs: ['basics', 'triggers', 'text', 'display', 'time', 'vfx'], visual: true },
    // 1.3: timer generator — drawn like a text cue ({t} = the time), with its own counting / colour / bar settings.
    timer:  { label: 'Timer',  icon: 'timer', tabs: ['basics', 'triggers', 'timer', 'text', 'display', 'vfx'], visual: true },
    fade:   { label: 'Fade',   icon: 'fade', tabs: ['basics', 'triggers'], target: true },
    wait:   { label: 'Wait',   icon: 'wait', tabs: ['basics', 'triggers'] },
    group:  { label: 'Group',  icon: 'group', tabs: ['basics', 'triggers'] },
    start:  { label: 'Start',  icon: 'start', tabs: ['basics', 'triggers'], target: true },
    stop:   { label: 'Stop',   icon: 'stop', tabs: ['basics', 'triggers'], target: true },
    pause:  { label: 'Pause',  icon: 'pause', tabs: ['basics', 'triggers'], target: true },
    devamp: { label: 'Devamp', icon: 'devamp', tabs: ['basics', 'triggers'], target: true },
    goto:   { label: 'Go To',  icon: 'goto', tabs: ['basics', 'triggers'], target: true },
    memo:   { label: 'Memo',   icon: 'memo', tabs: ['basics', 'triggers'] },
    // Stage 1 (docs/qlab5-parity.md): cues that change other cues, finishing at once like Start / Stop.
    timecode: { label: 'Timecode', icon: 'wait', tabs: ['basics', 'triggers', 'tcout'] },
    midifile: { label: 'MIDI File', icon: 'midi', tabs: ['basics', 'triggers', 'mfile'] },
    network: { label: 'Network', icon: 'network', tabs: ['basics', 'triggers', 'net'] },
    script: { label: 'Script', icon: 'script', tabs: ['basics', 'triggers', 'script'] },
    light:  { label: 'Light',  icon: 'light', tabs: ['basics', 'triggers', 'light'] },
    midi:   { label: 'MIDI',   icon: 'midi', tabs: ['basics', 'triggers', 'midi'] },
    arm:    { label: 'Arm',    icon: 'arm', tabs: ['basics', 'triggers'], target: true },
    disarm: { label: 'Disarm', icon: 'disarm', tabs: ['basics', 'triggers'], target: true },
    load:   { label: 'Load',   icon: 'load', tabs: ['basics', 'triggers'], target: true },
    retarget: { label: 'Target', icon: 'retarget', tabs: ['basics', 'triggers'], target: true },
    reset:  { label: 'Reset',  icon: 'reset', tabs: ['basics', 'triggers'], target: true },
  };

  const COLORS = { '': 'None', red: 'Red', orange: 'Orange', yellow: 'Yellow', green: 'Green', blue: 'Blue', purple: 'Purple', grey: 'Grey' };

  const COMMON = {
    number: '', name: '', notes: '', color: '', color2: '', armed: true, // color2: the colour once the cue has run
    continueMode: 'none', preWait: 0, postWait: 0, timeDisplay: 'remaining',
    hotkey: '', wallClockOn: false, wallClock: '', tcTrigOn: false, tcTrigAt: '00:00:00:00', midiTrigOn: false, midiTrigKind: 'noteon', midiTrigChannel: 'any', midiTrigB1: 'any', midiTrigB2: '>0',
    // Link to next: when this cue ends, the cue below it (list / group) or the next square (cart)
    // starts; the last one links back to the first.
    linkNext: false,
    // Transition to the next cue (video / image / text; audio: crossfade only), set on the outgoing cue.
    xfadeNext: false, xfadeTime: 1, ftbNext: false, ftbTime: 1,
  };
  // soundTrack: which sound track of a film with several is played (0 = the first).
  // alpha: what to do with a file that has transparency — '' (not decided yet), 'keep' or 'flatten'.
  const MEDIA = { file: '', duration: 0, start: 0, end: 0, loops: 1, endAction: 'stop', rate: 1, holdPitch: true, fadeIn: 0, fadeOut: 0, alpha: '', soundTrack: 0 };
  // blend: CSS mix-blend-mode of the layer; replaceLayer: starting this cue fades out whatever else
  // is on the same output + layer (over this cue's fade-in time).
  const DISPLAY = { output: 'main', layer: 1, fit: 'contain', opacity: 1, posX: 0, posY: 0, scaleX: 1, scaleY: 1, lockScale: true, rotation: 0, rotationX: 0, rotationY: 0, anchorX: 0, anchorY: 0,
    blend: 'normal', replaceLayer: false, scaling: 'smooth' };
  // Crop (each edge, % of the picture), soft edge (% of the width and height, fades the picture out at its borders) and mirror. Stage 5.
  const CROP = { cropL: 0, cropR: 0, cropT: 0, cropB: 0, feather: 0, flipH: false, flipV: false };
  const BLENDS = { normal: 'Normal', screen: 'Screen', 'plus-lighter': 'Add', multiply: 'Multiply', overlay: 'Overlay', lighten: 'Lighten', darken: 'Darken', difference: 'Difference' };
  // gainAuto: [{ t: file time (s), db }] — the purple automation line; when on it drives the volume.
  const LEVELS = { device: '', volume: 0, pan: 0, mute: false, solo: false, gainAutoOn: false, gainAuto: [] };
  // New cues start with −3 dB input trim (headroom to boost); double-click on the knob still resets to 0.
  const TRIM = { trimDb: -3, channelMode: 'stereo', matrix: [0, -60, -60, 0], invertL: false, invertR: false };
  const AFX = {
    afxBypass: false, // bypass the whole built-in effect chain (settings kept)
    hpfOn: false, hpf: 80, lpfOn: false, lpf: 12000,
    eqOn: false, eqLowFreq: 200, eqLow: 0, eqMidFreq: 1000, eqMid: 0, eqMidQ: 0.9, eqHighFreq: 6000, eqHigh: 0,
    denoiseOn: false, denoise: 50, // background denoiser on/off + amount, 0–100 %
    // De-esser: sidechain band (high-pass … low-pass), dynamic bell cut at freq/Q above threshold.
    deessOn: false, deessListen: false, deessThresh: -30, deessFreq: 6500, deessQ: 2, deessHp: 3000, deessLp: 12000,
    compOn: false, compThreshold: -24, compRatio: 4, compAttack: 0.003, compRelease: 0.25, compMakeup: 0,
    compSidechain: '', // id of another cue whose audio drives this compressor (ducking); '' = its own audio
    // Extra effect slot: fxType 'off' | 'echo' | 'notch'. Echo uses fxTime (s), fxFeedback (%), fxMix (%); notch uses fxFreq (Hz), fxQ.
    fxType: 'off', fxTime: 0.35, fxFeedback: 35, fxMix: 30, fxFreq: 1000, fxQ: 8,
    // Stereo VST3 insert chain, processed by the native host (native/bin/sp-vsthost.exe).
    vst: { bypass: false, slots: [] },
  };
  const VFX = { brightness: 100, contrast: 100, saturate: 100, hue: 0, blur: 0, grayscale: 0, sepia: 0, invert: 0 };

  const PER_TYPE = {
    video: { ...MEDIA, ...DISPLAY, ...CROP, ...LEVELS, ...TRIM, ...AFX, ...VFX },
    audio: { ...MEDIA, ...LEVELS, ...TRIM, ...AFX },
    image: { file: '', duration: 0, fadeIn: 0, fadeOut: 0, ...DISPLAY, ...CROP, ...VFX },
    text: {
      text: 'Text', fontFamily: 'Segoe UI', fontSize: 8, textColor: '#ffffff', bgColor: '#000000', bgOpacity: 0,
      align: 'center', bold: true, duration: 0, fadeIn: 0, fadeOut: 0, ...DISPLAY, ...CROP, fit: 'contain', ...VFX,
      // V7: style + live text. textMode: static | clock | countdown | countup ({t} in the text = the time).
      italic: false, valign: 'middle', margin: 4, letterSpacing: 0, lineHeight: 1.15,
      outlineOn: false, outlineWidth: 0.3, outlineColor: '#000000',
      shadowOn: false, shadowColor: '#000000', shadowBlur: 0.8, shadowX: 0.25, shadowY: 0.25,
      textMode: 'static', countFrom: 300, countTo: '', clockFormat: 'HH:MM:SS', textTemplate: '',
    },
    // timerMode: down (from a duration) | until (a time of day) | up (stopwatch).
    // timerEnd (at 0): hold (stay on 0) | overtime (keep counting, shown +m:ss) | message (show timerEndText) | stop (cue ends).
    timer: {
      text: '{t}', fontFamily: 'Segoe UI', fontSize: 20, textColor: '#ffffff', bgColor: '#000000', bgOpacity: 0,
      align: 'center', bold: true, fadeIn: 0, fadeOut: 0, ...DISPLAY, ...CROP, fit: 'contain', ...VFX,
      italic: false, valign: 'middle', margin: 4, letterSpacing: 0, lineHeight: 1.15,
      outlineOn: false, outlineWidth: 0.3, outlineColor: '#000000',
      shadowOn: false, shadowColor: '#000000', shadowBlur: 0.8, shadowX: 0.25, shadowY: 0.25,
      timerMode: 'down', timerFrom: 300, timerUntil: '', timerFormat: 'auto', timerTenths: false, timerTabular: true,
      timerEnd: 'hold', timerEndText: "TIME'S UP",
      timerWarnOn: true, timerWarnAt: 60, timerWarnColor: '#ffb020',
      timerCritOn: true, timerCritAt: 10, timerCritColor: '#ff3b30', timerFlash: false,
      timerBar: 'none', timerBarHeight: 1.2, timerBarColor: '#ffffff',
    },
    fade: { target: '', duration: 3, curve: 'scurve', curvePts: '', fadeRelative: false, fadePos: false, toPosX: 0, toPosY: 0, fadeScale: false, toScale: 1, fadeRot: false, toRotation: 0, fadeVolume: true, toVolume: -60, fadeOpacity: true, toOpacity: 0, stopWhenDone: true },
    wait: { duration: 5 },
    group: { mode: 'parallel', collapsed: false, children: [], playlistLoop: false, playlistShuffle: false },
    start: { target: '' },
    stop: { target: '', fadeTime: 0 },
    pause: { target: '' },
    devamp: { target: '' },
    goto: { target: '' },
    memo: {},
    midifile: { file: '', midiPort: '', duration: 0 },
    timecode: { midiPort: '', tcRate: '30', tcStart: '00:00:00:00', duration: 0 },
    script: { scriptCode: '// Starts cue 2 and tells the operator. Off unless Settings > OSC > Run script cues is on.\napi.start("2");\napi.log("Cue " + cue.number + " ran");\n' },
    light: { lightProtocol: 'sacn', lightUniverse: 1, lightHost: '', lightChannels: '1=255', lightFade: 0, lightBlackout: false },
    network: { netProtocol: 'udp', netHost: '127.0.0.1', netPort: 53000, netKind: 'osc', netAddress: '/cue/1/start', netArgs: '', netText: '', netEol: 'none', netHex: '' },
    midi: { midiPort: '', midiType: 'voice', midiCmd: 'noteon', midiChannel: 1, midiB1: 60, midiB2: 100, mscCmd: 'go', mscDevice: 127, mscQ: '', mscList: '', mscPath: '', sysex: '' },
    arm: { target: '' },
    disarm: { target: '' },
    load: { target: '', loadTime: 0 }, // loadTime < 0 counts back from the end of the target
    reset: { target: '' },
    retarget: { target: '', newTarget: '' }, // changes the target of the cue it points at
  };

  let idCounter = 0;
  const newId = () => 'c' + Date.now().toString(36) + (idCounter++).toString(36) + Math.random().toString(36).slice(2, 5);

  function createCue(type, props = {}) {
    const cue = { id: newId(), type, ...JSON.parse(JSON.stringify(COMMON)), ...JSON.parse(JSON.stringify(PER_TYPE[type] || {})), ...props };
    if (!cue.name) cue.name = TYPES[type].label;
    return cue;
  }

  // Fill in fields added in later versions so old show files keep working.
  function normalize(cue) {
    // V4 shows had only a denoise amount (0 = off): turn that into the on/off switch + amount.
    if (cue.denoiseOn === undefined && 'denoise' in cue) { cue.denoiseOn = cue.denoise > 0; if (!cue.denoise) cue.denoise = 50; }
    const base = { ...COMMON, ...(PER_TYPE[cue.type] || {}) };
    for (const k in base) if (cue[k] === undefined) cue[k] = JSON.parse(JSON.stringify(base[k]));
    if (cue.children) cue.children.forEach(normalize);
    return cue;
  }

  function typeForFile(file) {
    const ext = file.split('.').pop().toLowerCase();
    if (VIDEO_EXT.includes(ext)) return 'video';
    if (AUDIO_EXT.includes(ext)) return 'audio';
    if (IMAGE_EXT.includes(ext)) return 'image';
    return null;
  }

  const baseName = (p) => p.split(/[\\/]/).pop().replace(/\.[^.]+$/, '');

  function fileUrl(p) {
    if (!p) return '';
    const norm = p.replace(/\\/g, '/');
    return 'file:///' + norm.split('/').map(encodeURIComponent).join('/').replace(/^([A-Za-z])%3A/, '$1:');
  }

  // --- tree helpers ---
  function walk(cues, fn, parent = null, depth = 0) {
    for (const c of cues) {
      if (fn(c, parent, depth) === false) return false;
      if (c.children && walk(c.children, fn, c, depth + 1) === false) return false;
    }
  }
  function find(cues, id) { let r = null; walk(cues, c => { if (c.id === id) { r = c; return false; } }); return r; }
  function parentOf(cues, id) { let r = null; walk(cues, (c, p) => { if (c.id === id) { r = p; return false; } }); return r; }
  function siblings(root, id) { const p = parentOf(root, id); return p ? p.children : root; }
  function flatten(cues, includeCollapsed = false) {
    const out = [];
    (function rec(list, depth, parent) {
      for (const c of list) {
        out.push({ cue: c, depth, parent });
        if (c.children && (includeCollapsed || !c.collapsed)) rec(c.children, depth + 1, c);
      }
    })(cues, 0, null);
    return out;
  }
  // Find: ids of the cues whose number, name, notes, file name or type contain the text, in list order (groups included).
  function findCues(cues, text) {
    const q = String(text || '').trim().toLowerCase(); if (!q) return [];
    return flatten(cues, true).filter(({ cue: c }) => [c.number, c.name, c.notes, c.file ? baseName(c.file) : '', TYPES[c.type] && TYPES[c.type].label].some(v => v && String(v).toLowerCase().includes(q))).map(r => r.cue.id);
  }
  // Paste cue properties: the settings every cue type shares (never id, type, target or media).
  const SHARED_PROPS = ['color', 'color2', 'notes', 'armed', 'preWait', 'postWait', 'continueMode', 'linkNext'];
  function propsOf(cue) { const o = {}; for (const k of SHARED_PROPS) o[k] = cue[k]; return o; }
  function descendants(cue) { const out = []; if (cue.children) walk(cue.children, c => { out.push(c); }); return out; }
  function isAncestor(a, b) { return descendants(a).some(c => c.id === b.id); }
  function removeFromTree(root, id) {
    const sib = siblings(root, id);
    const i = sib.findIndex(c => c.id === id);
    if (i >= 0) return sib.splice(i, 1)[0];
    return null;
  }
  function nextNumber(root) {
    let max = 0;
    walk(root, c => { const n = parseFloat(c.number); if (!isNaN(n) && n > max) max = n; });
    return String(Math.floor(max) + 1);
  }

  const dbToGain = (db) => (db <= -60 ? 0 : Math.pow(10, db / 20));
  // Gain automation value at file time t: linear in dB between points, held flat before/after.
  function autoDb(points, t) {
    if (!points || !points.length) return null;
    if (t <= points[0].t) return points[0].db;
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1], b = points[i];
      if (t <= b.t) return b.t === a.t ? b.db : a.db + (b.db - a.db) * (t - a.t) / (b.t - a.t);
    }
    return points[points.length - 1].db;
  }

  // Multi-step fade curve (stage 3b). Text "0.25:0.6, 0.5:0.9" = after 25 % of the time the fade is 60 % done, after 50 % it is 90 % done.
  // Points are joined by straight lines between (0,0) and (1,1). Bad or out-of-range pairs are dropped; no valid pair gives a straight line.
  // Output matrix (stage 4): four crosspoint levels in dB, [L→L, L→R, R→L, R→R]; -60 or less is off. Bad data = the straight-through default.
  // Slices (stage 8a): an audio cue can play several parts of its file in order, each a number of times.
  // cue.slices = [{ start, end, loops }]; end 0 = to the end of the file; loops 0 = forever (only the last slice can be forever).
  // Returns { slices: [{ start, end, len, loops }], total (file seconds over all passes, Infinity when the last repeats forever), infinite }.
  function slicePlan(cue, duration) {
    const out = [], src = Array.isArray(cue && cue.slices) ? cue.slices : [];
    for (const s of src) {
      if (!s || typeof s !== 'object') continue;
      const start = Math.max(0, Math.min(duration, +s.start || 0)), end = s.end > 0 && s.end < duration ? +s.end : duration;
      if (!(end - start >= 0.01)) continue;
      out.push({ start, end, len: end - start, loops: Number.isInteger(s.loops) && s.loops >= 0 ? Math.min(s.loops, 999) : 1 });
    }
    out.forEach((s, i) => { if (s.loops === 0 && i < out.length - 1) s.loops = 1; }); // forever only on the last slice kept
    const last = out[out.length - 1], infinite = !!last && last.loops === 0;
    return { slices: out, infinite, total: infinite ? Infinity : out.reduce((a, s) => a + s.len * s.loops, 0) };
  }
  function matrixGains(m) {
    const d = [0, -60, -60, 0], a = Array.isArray(m) && m.length === 4 ? m : d;
    return a.map((v, i) => { const n = Number(v); return M_dbToGain(Number.isFinite(n) ? Math.max(-60, Math.min(12, n)) : d[i]); });
  }
  const M_dbToGain = (db) => (db <= -60 ? 0 : Math.pow(10, db / 20));
  // CSS for a layer's crop, soft edge and mirror. Pure so it can be tested. Bad numbers count as 0; the visible part never shrinks to nothing.
  function cropStyle(c) {
    const n = (v, hi) => { const x = Number(v); return Number.isFinite(x) ? Math.max(0, Math.min(hi, x)) : 0; };
    let L = n(c.cropL, 99), R = n(c.cropR, 99), T = n(c.cropT, 99), B = n(c.cropB, 99);
    if (L + R > 99) { const k = 99 / (L + R); L *= k; R *= k; }
    if (T + B > 99) { const k = 99 / (T + B); T *= k; B *= k; }
    const f = n(c.feather, 50), r = (v) => Math.round(v * 1000) / 1000;
    const edge = (dir) => `linear-gradient(to ${dir}, transparent 0, #000 ${f}%, #000 ${100 - f}%, transparent 100%)`;
    return {
      clipPath: L || R || T || B ? `inset(${r(T)}% ${r(R)}% ${r(B)}% ${r(L)}%)` : '',
      mask: f > 0 ? `${edge('right')}, ${edge('bottom')}` : '',
      flipX: c.flipH === true ? -1 : 1, flipY: c.flipV === true ? -1 : 1,
    };
  }
  function parseCurve(text) {
    const pts = [];
    for (const part of String(text || '').split(/[,;\s]+/)) {
      const m = /^(\d*\.?\d+):(-?\d*\.?\d+)$/.exec(part); if (!m) continue;
      const x = Number(m[1]), y = Number(m[2]); if (x > 0 && x < 1 && y >= -1 && y <= 2) pts.push([x, y]);
    }
    pts.sort((a, b) => a[0] - b[0]);
    return pts.filter((p, i) => i === 0 || p[0] > pts[i - 1][0]);
  }
  function curveFn(text) {
    const pts = [[0, 0], ...parseCurve(text), [1, 1]];
    return (p) => {
      if (p <= 0) return 0; if (p >= 1) return 1;
      for (let i = 1; i < pts.length; i++) if (p <= pts[i][0]) { const [x0, y0] = pts[i - 1], [x1, y1] = pts[i]; return y0 + (y1 - y0) * (p - x0) / (x1 - x0); }
      return 1;
    };
  }
  function fmtTime(sec, tenths = true) {
    if (sec == null || !isFinite(sec)) return '∞';
    const neg = sec < 0; sec = Math.abs(sec);
    const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = sec % 60;
    const ss = tenths ? s.toFixed(1).padStart(4, '0') : String(Math.floor(s)).padStart(2, '0');
    return (neg ? '-' : '') + (h ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${String(m).padStart(2, '0')}:${ss}`);
  }
  function parseTime(str) {
    if (typeof str === 'number') return str;
    str = String(str).trim();
    if (!str) return 0;
    const parts = str.split(':').map(Number);
    if (parts.some(isNaN)) return NaN;
    return parts.reduce((acc, v) => acc * 60 + v, 0);
  }

  // ---- Timer cue ----
  // Seconds left (down / until) or counted (up) for a timer cue, `t` seconds after it started, `adj` = live +/-.
  function timerLeft(c, t, adj = 0) {
    if (c.timerMode === 'up') return { up: true, v: t + adj, left: Infinity, total: Infinity };
    if (c.timerMode === 'until') {
      const m = /^(\d{1,2}):(\d{2})(?::(\d{2}))?$/.exec(String(c.timerUntil || '').trim());
      if (!m) return { left: 0, total: 0, bad: true };
      const now = new Date(), target = new Date(now);
      target.setHours(+m[1], +m[2], +(m[3] || 0), 0);
      let left = (target - now) / 1000 + adj;
      if (left < -12 * 3600) left += 24 * 3600;          // 01:00 typed at 23:00 = tomorrow
      return { left, total: null };
    }
    const total = (c.timerFrom || 0) + adj;
    return { left: total - t, total };
  }
  // Format seconds the way the timer cue is set: auto (m:ss, h:mm:ss past an hour) | hms | ms (total minutes) | s.
  // Counting down rounds up (shows 00:01 until the very end, 00:00 exactly at zero); counting up rounds down.
  function fmtTimer(sec, c, up = false) {
    const tenths = !!c.timerTenths, q = tenths ? 10 : 1;
    let a = Math.max(0, sec);
    a = (up ? Math.floor(a * q + 1e-6) : Math.ceil(a * q - 1e-6)) / q;
    const whole = Math.floor(a + 1e-9), dec = tenths ? '.' + Math.round((a - whole) * 10) % 10 : '';
    const two = (n) => String(n).padStart(2, '0');
    const h = Math.floor(whole / 3600), m = Math.floor((whole % 3600) / 60), s = whole % 60;
    switch (c.timerFormat) {
      case 'hms': return `${two(h)}:${two(m)}:${two(s)}${dec}`;
      case 'ms': return `${two(Math.floor(whole / 60))}:${two(s)}${dec}`;
      case 's': return `${whole}${dec}`;
      default: return (h ? `${h}:${two(m)}:${two(s)}` : `${two(m)}:${two(s)}`) + dec;
    }
  }

  window.Model = {
    findCues, propsOf, parseCurve, curveFn, slicePlan, matrixGains, cropStyle, TYPES, TAB_LABELS, ALL_TABS, COLORS, BLENDS, createCue, normalize, typeForFile, baseName, fileUrl,
    walk, find, parentOf, siblings, flatten, descendants, isAncestor, removeFromTree, nextNumber,
    dbToGain, autoDb, fmtTime, parseTime, newId, timerLeft, fmtTimer,
  };
})();
