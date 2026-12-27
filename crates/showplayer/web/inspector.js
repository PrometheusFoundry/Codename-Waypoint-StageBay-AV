// Inspector: tabbed property editor laid out to fit the panel without scrolling.
// Each tab is a list of blocks: field grids, knob "channel strips", or a side panel (waveform).
// Edits apply to every selected cue a field applies to (selecting a group also edits its children
// for fields the group itself doesn't have).
(function () {
  const M = Model;
  const isMedia = (c) => c.type === 'video' || c.type === 'audio';
  const isVisual = (c) => ['video', 'image', 'text', 'timer'].includes(c.type);
  const isTimer = (c) => c.type === 'timer';
  const T = (c) => M.TYPES[c.type];

  const kn = (k, label, min, max, o = {}) => ({ k, t: 'knob', l: label, min, max, ...o });
  const SCHEMA = {
    basics: [
      { cols: [
        { title: 'Cue', w: 1, lw: 72, fields: [
        { k: 'number', l: 'Number', t: 'text', single: true },
        { k: 'name', l: 'Name', t: 'text' },
        { k: 'color', l: 'Colour', t: 'select', opts: M.COLORS },
        { k: 'color2', l: 'Colour after start', t: 'select', opts: M.COLORS, title: 'The cue changes to this colour once it has run' },
        { k: 'armed', l: 'Armed', t: 'check' },
        { k: 'timeDisplay', l: 'Timer', t: 'select', opts: { remaining: 'Count down', elapsed: 'Count up' } },
        ] },
        { title: 'Source', w: 1.5, lw: 84, fields: [
        { k: 'file', l: 'File', t: 'file' },
        { k: 'target', l: 'Target cue', t: 'target', when: (c) => T(c).target },
        { k: 'mode', l: 'Group mode', t: 'select', opts: { parallel: 'Start all children together (timeline)', sequence: 'Play children in sequence', playlist: 'Playlist (loop / shuffle)', first: 'Start first, then enter', firstonly: 'Start first only', random: 'Start one at random' } },
        { k: 'playlistLoop', l: 'Loop', t: 'check', when: (c) => c.type === 'group' && c.mode === 'playlist' },
        { k: 'playlistShuffle', l: 'Shuffle', t: 'check', when: (c) => c.type === 'group' && c.mode === 'playlist', title: 'A new random order on every pass' },
        { k: '_children', l: 'Play order', t: 'children', rows: 4, single: true, when: (c) => c.type === 'group', title: 'Drag to reorder, or use ↑ ↓ — this is the order the children play in' },
        { k: 'duration', l: 'Duration', t: 'time', when: (c) => c.type === 'wait' || c.type === 'fade' },
        { k: 'fadeTime', l: 'Fade out', t: 'time', when: (c) => c.type === 'stop' },
        { k: 'newTarget', l: 'New target', t: 'target', when: (c) => c.type === 'retarget', title: 'The cue above is pointed at this cue when this Target cue runs' },
        { k: 'loadTime', l: 'Load to time', t: 'time', when: (c) => c.type === 'load', title: 'Time the target is held at, paused. Negative counts back from its end.' },
        { k: 'text', l: 'Text', t: 'textarea', rows: 2 },
        ] },
        { title: 'Fade', w: 1.2, lw: 84, fields: [
        { k: 'curve', l: 'Fade curve', t: 'select', opts: { scurve: 'S-curve', linear: 'Linear', fast: 'Fast start', slow: 'Slow start', custom: 'Custom steps' } },
        { k: 'curvePts', l: 'Steps', t: 'text', when: (c) => c.type === 'fade' && c.curve === 'custom', placeholder: '0.25:0.6, 0.5:0.9', title: 'time:amount pairs between 0 and 1 (25 % of the time = 60 % of the way). Straight lines between them.' },
        { k: 'fadeRelative', l: 'Relative', t: 'check', title: 'The To values are changes from where the target is now, not destinations' },
        { k: 'fadeVolume', l: 'Fade level', t: 'check' },
        { k: 'toVolume', l: 'To level', t: 'range', min: -60, max: 12, step: 0.5, unit: 'dB', when: (c) => c.type === 'fade' && c.fadeVolume },
        { k: 'fadeOpacity', l: 'Fade opacity', t: 'check' },
        { k: 'toOpacity', l: 'To opacity', t: 'range', min: 0, max: 1, step: 0.01, when: (c) => c.type === 'fade' && c.fadeOpacity },
        { k: 'fadePos', l: 'Move', t: 'check', when: (c) => c.type === 'fade', title: 'Move the target picture' },
        { k: 'toPosX', l: 'To X (%)', t: 'num', step: 1, when: (c) => c.type === 'fade' && c.fadePos },
        { k: 'toPosY', l: 'To Y (%)', t: 'num', step: 1, when: (c) => c.type === 'fade' && c.fadePos },
        { k: 'fadeScale', l: 'Scale', t: 'check', when: (c) => c.type === 'fade', title: 'Grow or shrink the target picture (relative: a multiplier)' },
        { k: 'toScale', l: 'To scale', t: 'num', min: 0.01, max: 20, step: 0.05, when: (c) => c.type === 'fade' && c.fadeScale },
        { k: 'fadeRot', l: 'Rotate', t: 'check', when: (c) => c.type === 'fade' },
        { k: 'toRotation', l: 'To angle (°)', t: 'num', step: 1, when: (c) => c.type === 'fade' && c.fadeRot },
        { k: 'stopWhenDone', l: 'Stop at end', t: 'check' },
        ] },
        { title: 'Sequence', w: 1, lw: 72, fields: [
        { k: 'continueMode', l: 'Continue', t: 'select', opts: { none: 'Do not continue', 'auto-continue': 'Auto-continue', 'auto-follow': 'Auto-follow' } },
        { k: 'preWait', l: 'Pre-wait', t: 'time' },
        { k: 'postWait', l: 'Post-wait', t: 'time', when: (c) => c.continueMode === 'auto-continue' },
        ] },
        { title: 'Notes', w: 1.2, lw: 58, fields: [
        { k: 'notes', l: 'Notes', t: 'textarea', rows: 3 },
        { k: '_thumb', l: 'Preview', t: 'thumb', single: true, rows: 2, when: (c) => c.type === 'video' || c.type === 'image' },
        ] },
      ] },
    ],
    triggers: [
      { cols: [
        { title: 'Keyboard', lw: 64, fields: [{ k: 'hotkey', l: 'Hotkey', t: 'hotkey' }] },
        { title: 'MIDI', w: 1.3, lw: 70, fields: [
          { k: 'midiTrigOn', l: 'Start on MIDI', t: 'check', title: 'Needs MIDI input switched on in Settings > MIDI' },
          { k: 'midiTrigKind', l: 'Message', t: 'select', opts: { noteon: 'Note On', noteoff: 'Note Off', cc: 'Control Change', pc: 'Program Change' }, when: (c) => c.midiTrigOn },
          { k: 'midiTrigChannel', l: 'Channel', t: 'text', placeholder: 'any or 1-16', when: (c) => c.midiTrigOn },
          { k: 'midiTrigB1', l: 'Byte 1', t: 'text', placeholder: 'number or any', when: (c) => c.midiTrigOn, title: 'Note, controller or program number' },
          { k: 'midiTrigB2', l: 'Byte 2', t: 'text', placeholder: '>0, number or any', when: (c) => c.midiTrigOn && c.midiTrigKind !== 'pc', title: 'Velocity or value: a number, >n, <n or any' },
          { k: '_trigCap', l: '', t: 'button', label: 'Capture from MIDI', when: (c) => c.midiTrigOn, action: (cues, a) => { if (!(a.midiPorts && a.midiPorts.on)) return a.toast('Switch on MIDI input in Settings > MIDI first', 'error'); a.onMidiCaptured = (d) => { a.editMany(cues, { midiTrigKind: d.kind, midiTrigChannel: String(d.channel), midiTrigB1: String(d.b1), midiTrigB2: d.kind === 'pc' ? 'any' : String(d.b2) }); a.onMidiCaptured = null; }; a.pb('midiCapture', { on: true }); a.toast('Press a key or move a control on your MIDI device', 'ok'); } },
        ] },
        { title: 'Timecode', w: 1.1, lw: 70, fields: [
          { k: 'tcTrigOn', l: 'Start at timecode', t: 'check', title: 'Needs MIDI input on (Settings > MIDI) and an MTC source. Fires when the clock runs forward over this time.' },
          { k: 'tcTrigAt', l: 'At', t: 'text', placeholder: 'HH:MM:SS:FF', when: (c) => c.tcTrigOn },
        ] },
        { title: 'Time of day', lw: 96, fields: [
          { k: 'wallClockOn', l: 'Start at a time', t: 'check' },
          { k: 'wallClock', l: 'At (HH:MM:SS)', t: 'text', placeholder: '20:00:00', when: (c) => c.wallClockOn },
        ] },
        { title: 'OSC', w: 1.6, lw: 64, fields: [
          { k: 'osc', l: 'Addresses', t: 'info', single: true, value: (c) => c.number
            ? `/cue/${c.number}/start   /cue/${c.number}/stop   /cue/${c.number}/pause   /cue/${c.number}/select` +
              (c.type === 'timer' ? `   /cue/${c.number}/timer/add <seconds>   /cue/${c.number}/timer/restart` : '')
            : 'Give this cue a number to control it over OSC.' },
        ] },
      ] },
    ],
    display: [
      { cols: [
        { title: 'Crop and edges', lw: 92, fields: [
        { k: 'cropL', l: 'Crop left (%)', t: 'num', min: 0, max: 99, step: 1 },
        { k: 'cropR', l: 'Crop right (%)', t: 'num', min: 0, max: 99, step: 1 },
        { k: 'cropT', l: 'Crop top (%)', t: 'num', min: 0, max: 99, step: 1 },
        { k: 'cropB', l: 'Crop bottom (%)', t: 'num', min: 0, max: 99, step: 1 },
        { k: 'feather', l: 'Soft edge (%)', t: 'num', min: 0, max: 50, step: 1, title: 'Fades the picture out toward its borders, for blending two projectors' },
        { k: 'flipH', l: 'Mirror', t: 'check', title: 'Flip left to right' },
        { k: 'flipV', l: 'Flip', t: 'check', title: 'Flip top to bottom' },
        ] },
        { title: 'Output', lw: 92, fields: [
        { k: 'output', l: 'Output', t: 'output' },
        { k: 'layer', l: 'Layer', t: 'num', min: 1, max: 99, step: 1 },
        { k: 'fit', l: 'Fit', t: 'select', opts: { contain: 'Black bars (fit)', cover: 'Fill (crop edges)', fill: 'Stretch', none: 'Native size' }, title: 'How a picture that is not the shape of the screen fills it (applied live, no conversion needed)', when: (c) => c.type !== 'text' && c.type !== 'timer' },
        { k: 'blend', l: 'Blend mode', t: 'select', opts: M.BLENDS, title: 'How this layer mixes with the layers below it (Screen / Add for light effects, Multiply for shadows)' },
        { k: 'replaceLayer', l: 'Replace layer', t: 'check', title: 'Starting this cue fades out other cues on the same output and layer (over this cue\'s fade-in)' },
        ] },
        { title: 'Position', lw: 84, fields: [
        { k: 'posX', l: 'Position X', t: 'range', min: -100, max: 100, step: 0.5, unit: '%' },
        { k: 'posY', l: 'Position Y ↑', t: 'range', min: -100, max: 100, step: 0.5, unit: '%' },
        { k: 'rotation', l: 'Rotation', t: 'range', min: -180, max: 180, step: 0.5, unit: '°' },
        { k: 'opacity', l: 'Opacity', t: 'range', min: 0, max: 1, step: 0.01 },
        ] },
        { title: 'Scale', lw: 84, fields: [
        { k: 'scaleX', l: 'Scale', t: 'range', min: 0, max: 4, step: 0.01, unit: '×' },
        { k: 'lockScale', l: 'Lock aspect', t: 'check' },
        { k: 'scaleY', l: 'Scale Y', t: 'range', min: 0, max: 4, step: 0.01, unit: '×', when: (c) => !c.lockScale },
        { k: '_resetGeo', l: '', t: 'button', label: 'Reset geometry', when: isVisual,
          action: (cues, app) => app.editMany(cues, { opacity: 1, posX: 0, posY: 0, scaleX: 1, scaleY: 1, rotation: 0, lockScale: true }) },
        ] },
      ] },
    ],
    // Timecode cues (stage 6): send MIDI Timecode out of a patched port.
    tcout: [
      { cols: [
        { title: 'Timecode out (MTC)', w: 1.6, lw: 84, fields: [
        { k: 'midiPort', l: 'MIDI port', t: 'select', opts: (a) => ({ '': '(unpatched: does nothing)', ...Object.fromEntries(((a.midiPorts && a.midiPorts.outputs) || []).map(n => [n, n])) }) },
        { k: 'tcRate', l: 'Frame rate', t: 'select', opts: { '24': '24', '25': '25', '29.97': '29.97 drop frame', '30': '30' } },
        { k: 'tcStart', l: 'Start at', t: 'text', placeholder: 'HH:MM:SS:FF' },
        { k: 'duration', l: 'Run for', t: 'time', title: '0 = until stopped' },
        ] },
      ] },
    ],
    // MIDI File cues (stage 2g): play a .mid file out of a patched port. Pausing and stopping silence the notes.
    mfile: [
      { cols: [
        { title: 'MIDI file', w: 1.6, lw: 80, fields: [
        { k: 'file', l: 'File', t: 'file' },
        { k: 'midiPort', l: 'MIDI port', t: 'select', opts: (a) => ({ '': '(unpatched: does nothing)', ...Object.fromEntries(((a.midiPorts && a.midiPorts.outputs) || []).map(n => [n, n])) }) },
        { k: 'duration', l: 'Length', t: 'time', title: 'Filled in when the file is first played' },
        ] },
      ] },
    ],
    // Network cues (stage 2f): one OSC, text or hex message to a host and port over UDP or TCP.
    net: [
      { cols: [
        { title: 'Destination', w: 1.2, lw: 80, fields: [
        { k: 'netProtocol', l: 'Protocol', t: 'select', opts: { udp: 'UDP', tcp: 'TCP' } },
        { k: 'netHost', l: 'Host', t: 'text', placeholder: '192.168.1.20 or name.local', title: 'This PC and the local network only, unless Settings > OSC allows other hosts' },
        { k: 'netPort', l: 'Port', t: 'num', min: 1, max: 65535, step: 1 },
        { k: '_netTest', l: '', t: 'button', label: 'Send message now', action: (cues, a) => a.pb('netTest', { id: cues[0].id }) },
        ] },
        { title: 'Message', w: 1.5, lw: 80, fields: [
        { k: 'netKind', l: 'Type', t: 'select', opts: { osc: 'OSC message', text: 'Text', hex: 'Hex bytes' } },
        { k: 'netAddress', l: 'OSC address', t: 'text', when: (c) => c.netKind === 'osc', placeholder: '/cue/1/start' },
        { k: 'netArgs', l: 'Arguments', t: 'text', when: (c) => c.netKind === 'osc', placeholder: '1 0.5 "text" true' },
        { k: 'netText', l: 'Text', t: 'textarea', rows: 2, when: (c) => c.netKind === 'text' },
        { k: 'netEol', l: 'Line ending', t: 'select', opts: { none: 'None', cr: 'CR', lf: 'LF', crlf: 'CR LF' }, when: (c) => c.netKind === 'text' },
        { k: 'netHex', l: 'Bytes (hex)', t: 'textarea', rows: 2, when: (c) => c.netKind === 'hex', placeholder: '01 02 FF' },
        ] },
      ] },
    ],
    // Script cues (stage 9b): a short script that can start, stop, arm and disarm cues. Runs in an isolated worker, off unless Settings turns it on.
    script: [
      { cols: [
        { title: 'Script', w: 2.4, lw: 60, fields: [
        { k: 'scriptCode', l: 'Code', t: 'textarea', rows: 9, placeholder: 'api.start("2"); api.stop("3"); api.arm("4"); api.disarm("5"); api.log("text")', title: 'JavaScript. It can only call api.start, api.stop, api.arm, api.disarm (cue number) and api.log (text); no files, network or timers; it is stopped after 1 second.' },
        { k: '_scriptTest', l: '', t: 'button', label: 'Run this script now', action: (cues, a) => a.pb('scriptTest', { id: cues[0].id }) },
        ] },
      ] },
    ],
    // Light cues (stage 9a): set DMX channels on one universe over Art-Net or sACN, with a fade. Levels stay until another light cue changes them.
    light: [
      { cols: [
        { title: 'Output', w: 1.2, lw: 80, fields: [
        { k: 'lightProtocol', l: 'Protocol', t: 'select', opts: { sacn: 'sACN (E1.31)', artnet: 'Art-Net' } },
        { k: 'lightUniverse', l: 'Universe', t: 'num', min: 0, max: 63999, step: 1, title: 'sACN 1 to 63999, Art-Net 0 to 32767' },
        { k: 'lightHost', l: 'Send to', t: 'text', placeholder: '(sACN multicast / Art-Net broadcast)', title: 'Leave empty for the standard multicast or broadcast address, or give one device. This PC and the local network only, unless Settings > OSC allows other hosts' },
        ] },
        { title: 'Levels', w: 1.5, lw: 80, fields: [
        { k: 'lightChannels', l: 'Channels', t: 'textarea', rows: 2, placeholder: '1=255 2-4=50% 10=full 11=off', title: 'channel=level, 0 to 255, a percent, full or off. A range is 2-4=50%' },
        { k: 'lightFade', l: 'Fade (s)', t: 'num', min: 0, max: 3600, step: 0.1 },
        { k: 'lightBlackout', l: 'Others to 0', t: 'check', title: 'Set every channel not listed to 0 on this universe' },
        { k: '_lightTest', l: '', t: 'button', label: 'Run this cue now', action: (cues, a) => a.pb('lightTest', { id: cues[0].id }) },
        ] },
      ] },
    ],
    // MIDI cues (stage 2e): one message out of a patched port. Unpatched cues do nothing.
    midi: [
      { cols: [
        { title: 'Output', w: 1.2, lw: 80, fields: [
        { k: 'midiPort', l: 'MIDI port', t: 'select', opts: (a) => ({ '': '(unpatched: does nothing)', ...Object.fromEntries(((a.midiPorts && a.midiPorts.outputs) || []).map(n => [n, n])) }), title: 'Output port; the list fills in once the playback window has found the ports' },
        { k: 'midiType', l: 'Message', t: 'select', opts: { voice: 'MIDI voice message', msc: 'MIDI Show Control', sysex: 'SysEx' } },
        { k: '_midiTest', l: '', t: 'button', label: 'Send message now', action: (cues, a) => a.pb('midiTest', { id: cues[0].id }) },
        ] },
        { title: 'Voice message', w: 1.2, lw: 80, fields: [
        { k: 'midiCmd', l: 'Command', t: 'select', opts: { noteon: 'Note On', noteoff: 'Note Off', cc: 'Control Change', pc: 'Program Change', pressure: 'Key Pressure', chpressure: 'Channel Pressure', bend: 'Pitch Bend' }, when: (c) => c.midiType === 'voice' },
        { k: 'midiChannel', l: 'Channel', t: 'num', min: 1, max: 16, step: 1, when: (c) => c.midiType === 'voice' },
        { k: 'midiB1', l: 'Byte 1', t: 'num', min: 0, max: 127, step: 1, when: (c) => c.midiType === 'voice', title: 'Note number, controller number, program number' },
        { k: 'midiB2', l: 'Byte 2', t: 'num', min: 0, max: 127, step: 1, when: (c) => c.midiType === 'voice' && c.midiCmd !== 'pc' && c.midiCmd !== 'chpressure', title: 'Velocity, controller value' },
        ] },
        { title: 'Show control / SysEx', w: 1.4, lw: 80, fields: [
        { k: 'mscCmd', l: 'MSC command', t: 'select', opts: { go: 'GO', stop: 'STOP', resume: 'RESUME', load: 'LOAD', all_off: 'ALL OFF', reset: 'RESET' }, when: (c) => c.midiType === 'msc' },
        { k: 'mscDevice', l: 'Device id', t: 'num', min: 0, max: 127, step: 1, when: (c) => c.midiType === 'msc', title: '127 = every device' },
        { k: 'mscQ', l: 'Cue number', t: 'text', when: (c) => c.midiType === 'msc', placeholder: 'digits and dots' },
        { k: 'mscList', l: 'Cue list', t: 'text', when: (c) => c.midiType === 'msc' },
        { k: 'mscPath', l: 'Cue path', t: 'text', when: (c) => c.midiType === 'msc' },
        { k: 'sysex', l: 'Bytes (hex)', t: 'textarea', rows: 3, when: (c) => c.midiType === 'sysex', placeholder: 'F0 7F 7F 06 01 F7 (F0 and F7 are added if left out)' },
        ] },
      ] },
    ],
    // Timer cues: how it counts, how it looks, colours as it runs out, bar and fades. Style is on Text & Style.
    timer: [
      { cols: [
        { title: 'Count', w: 1.25, lw: 74, fields: [
        { k: 'timerMode', l: 'Mode', t: 'select', opts: { down: 'Count down from…', until: 'Count down to a time', up: 'Count up (stopwatch)' } },
        { k: 'timerFrom', l: 'From', t: 'time', when: (c) => c.timerMode === 'down', title: 'Start value — seconds, m:ss or h:mm:ss' },
        { k: 'timerUntil', l: 'Until', t: 'text', placeholder: 'HH:MM or HH:MM:SS', when: (c) => c.timerMode === 'until', title: 'Time of day to count down to (24 h), e.g. 20:00' },
        { k: 'timerEnd', l: 'At zero', t: 'select', opts: { hold: 'Hold on 00:00', overtime: 'Overtime (+0:12…)', message: 'Show a message', stop: 'Stop the cue' }, when: (c) => c.timerMode !== 'up',
          title: 'Stop the cue: its fade-out ends exactly at zero, then Auto-follow / Link to next fire' },
        { k: 'timerEndText', l: 'Message', t: 'text', when: (c) => c.timerMode !== 'up' && c.timerEnd === 'message' },
        { k: '_tadj', l: 'Adjust', t: 'timeradj', single: true, title: 'While the timer runs these change it live (also over OSC: /cue/<n>/timer/add <seconds>). Stopped: they change the start value.' },
        ] },
        { title: 'Format', lw: 82, fields: [
        { k: 'timerFormat', l: 'Format', t: 'select', opts: { auto: 'Auto (m:ss, h:mm:ss)', hms: 'hh:mm:ss', ms: 'mm:ss (minutes past 60)', s: 'Seconds only' } },
        { k: 'timerTenths', l: 'Tenths', t: 'check', title: 'Show tenths of a second (00:09.4)' },
        { k: 'timerTabular', l: 'Steady digits', t: 'check', title: 'Every digit the same width, so the timer does not wobble sideways as it counts' },
        { k: 'text', l: 'Text', t: 'textarea', rows: 2, placeholder: '{t} = the time, e.g. "Back in {t}"', title: '{t} is replaced by the time. Font, size, colour and position are on Text & Style / Display.' },
        ] },
        { title: 'Colours', lw: 86, fields: [
        { k: 'timerWarnOn', l: 'Warning', t: 'check' },
        { k: 'timerWarnAt', l: 'Warn from', t: 'time', when: (c) => c.timerMode !== 'up' && c.timerWarnOn, title: 'Turn the warning colour on with this much time left' },
        { k: 'timerWarnColor', l: 'Warn colour', t: 'color', when: (c) => c.timerMode !== 'up' && c.timerWarnOn },
        { k: 'timerCritOn', l: 'Critical', t: 'check' },
        { k: 'timerCritAt', l: 'Critical from', t: 'time', when: (c) => c.timerMode !== 'up' && c.timerCritOn },
        { k: 'timerCritColor', l: 'Crit. colour', t: 'color', when: (c) => c.timerMode !== 'up', title: 'Also the colour at zero / in overtime' },
        ] },
        { title: 'Bar and fades', lw: 74, fields: [
        { k: 'timerBar', l: 'Progress', t: 'select', opts: { none: 'No bar', bottom: 'Bar at the bottom', top: 'Bar at the top' }, when: (c) => c.timerMode !== 'up', title: 'A bar across the output that shrinks as time runs out (takes the warning colours)' },
        { k: 'timerBarHeight', l: 'Bar (%h)', t: 'num', min: 0.2, max: 20, step: 0.1, when: (c) => c.timerMode !== 'up' && c.timerBar !== 'none' },
        { k: 'timerBarColor', l: 'Bar colour', t: 'color', when: (c) => c.timerMode !== 'up' && c.timerBar !== 'none' },
        { k: 'timerFlash', l: 'Flash', t: 'check', when: (c) => c.timerMode !== 'up', title: 'Blink once a second when critical and at zero' },
        { k: 'fadeIn', l: 'Fade in', t: 'time' },
        { k: 'fadeOut', l: 'Fade out', t: 'time', title: 'When the cue is stopped (or, with “Stop the cue”, ending at zero)' },
        ] },
      ] },
    ],
    // Text cues: style, templates and live text (clock / countdown / count-up).
    text: [
      { cols: [
        { title: 'Content', w: 1.4, lw: 74, fields: [
        { k: '_tpl', l: 'Template', t: 'template', when: (c) => c.type === 'text' },
        { k: 'textMode', l: 'Live text', t: 'select', opts: { static: 'Static text', clock: 'Clock (time of day)', countdown: 'Countdown', countup: 'Count up (since GO)' },
          title: 'Live modes show a time; put {t} in the text to place it inside your own words' },
        { k: 'countFrom', l: 'Count from', t: 'time', when: (c) => c.textMode === 'countdown' && !c.countTo },
        { k: 'countTo', l: 'Or until (HH:MM)', t: 'text', placeholder: 'e.g. 20:00', when: (c) => c.textMode === 'countdown', title: 'Count down to a time of day instead of a duration' },
        { k: 'clockFormat', l: 'Format', t: 'select', opts: { 'HH:MM:SS': '24 h  HH:MM:SS', 'HH:MM': '24 h  HH:MM', 'h:MM AM': '12 h  h:MM AM' }, when: (c) => c.textMode === 'clock' },
        { k: 'text', l: 'Text', t: 'textarea', rows: 2, placeholder: (c) => c.textMode && c.textMode !== 'static' ? '{t} = the time, e.g. "Starts in {t}"' : '' },
        ] },
        { title: 'Font', lw: 84, fields: [
        { k: 'fontFamily', l: 'Font', t: 'font' },
        { k: 'fontSize', l: 'Size (%h)', t: 'num', min: 0.5, max: 60, step: 0.5 },
        { k: 'bold', l: 'Bold', t: 'check' },
        { k: 'italic', l: 'Italic', t: 'check' },
        { k: 'textColor', l: 'Colour', t: 'color' },
        ] },
        { title: 'Layout', lw: 84, fields: [
        { k: 'align', l: 'Align', t: 'select', opts: { left: 'Left', center: 'Centre', right: 'Right' } },
        { k: 'valign', l: 'Vertical', t: 'select', opts: { top: 'Top', middle: 'Middle', bottom: 'Bottom' } },
        { k: 'margin', l: 'Margin (%h)', t: 'num', min: 0, max: 40, step: 0.5 },
        { k: 'letterSpacing', l: 'Spacing (em)', t: 'num', min: -0.2, max: 1, step: 0.01 },
        { k: 'lineHeight', l: 'Line height', t: 'num', min: 0.7, max: 3, step: 0.05 },
        ] },
        { title: 'Box and outline', lw: 96, fields: [
        { k: 'bgColor', l: 'Box colour', t: 'color' },
        { k: 'bgOpacity', l: 'Box opacity', t: 'num', min: 0, max: 1, step: 0.05 },
        { k: 'outlineOn', l: 'Outline', t: 'check' },
        { k: 'outlineWidth', l: 'Outline (%h)', t: 'num', min: 0, max: 3, step: 0.05, when: (c) => c.outlineOn },
        { k: 'outlineColor', l: 'Outline colour', t: 'color', when: (c) => c.outlineOn },
        ] },
        { title: 'Shadow', lw: 72, fields: [
        { k: 'shadowOn', l: 'Shadow', t: 'check' },
        { k: 'shadowColor', l: 'Shadow colour', t: 'color', when: (c) => c.shadowOn },
        { k: 'shadowBlur', l: 'Blur (%h)', t: 'num', min: 0, max: 10, step: 0.1, when: (c) => c.shadowOn },
        { k: 'shadowX', l: 'Offset X', t: 'num', min: -5, max: 5, step: 0.05, when: (c) => c.shadowOn },
        { k: 'shadowY', l: 'Offset Y', t: 'num', min: -5, max: 5, step: 0.05, when: (c) => c.shadowOn },
        ] },
      ] },
    ],
    time: [
      { cols: [
        { title: 'Segment', lw: 78, fields: [
        { k: '_len', l: 'File length', t: 'info', when: isMedia, value: (c) => c.duration ? M.fmtTime(c.duration) : 'unknown' },
        { k: 'start', l: 'Start', t: 'time' },
        { k: 'end', l: 'End (0=EOF)', t: 'time' },
        { k: 'duration', l: 'Duration', t: 'time', when: (c) => c.type === 'image' || c.type === 'text', title: '0 = stay up until stopped' },
        { k: 'loops', l: 'Play count', t: 'playcount', title: 'Tick Loop to repeat forever (Devamp or Stop to exit)' },
        { k: 'slices', l: 'Slices', t: 'slices', when: (c) => c.type === 'audio', title: 'Play parts of the file in order, each a number of times. Empty = the whole file (Start, End and Play count above).' },
        { k: 'endAction', l: 'At end', t: 'select', opts: { stop: 'Stop', hold: 'Hold last frame' }, when: (c) => c.type === 'video' },
        ] },
        { title: 'Speed and fades', lw: 74, fields: [
        { k: 'rate', l: 'Rate', t: 'range', min: 0.25, max: 4, step: 0.05, unit: '×' },
        { k: 'holdPitch', l: 'Hold pitch', t: 'check', when: isMedia, title: 'Keep the original pitch when the speed changes (off = pitch follows speed, like tape)' },
        { k: 'fadeIn', l: 'Fade in', t: 'time' },
        { k: 'fadeOut', l: 'Fade out', t: 'time' },
        { k: 'gainAutoOn', l: 'Gain auto', t: 'check', when: isMedia, title: 'Follow the purple gain-automation line (edit it with Gain on the waveform)' },
        ] },
        { title: 'Next cue', lw: 86, fields: [
        { k: 'linkNext', l: 'Link to next', t: 'check', title: 'When this cue ends, the cue below it starts (or the next square, when started from a cart). The last one links back to the first.' },
        { k: 'xfadeNext', tk: 'xfadeTime', l: 'Crossfade', t: 'transition', when: (c) => isVisual(c) || isMedia(c), title: 'At the end of this cue, the next cue starts this many seconds early and the two crossfade on the same layer (no black in between). Audio: the two sounds overlap.' },
        { k: 'ftbNext', tk: 'ftbTime', l: 'Fade to black', t: 'transition', when: isVisual, title: 'The last seconds of this cue ramp smoothly down to black; when it reaches black, the next cue starts.' },
        ] },
      ] },
      { side: { k: '_wave', t: 'waveform', mode: 'time', when: isMedia } },
    ],
    // Audio = former Audio Levels + Audio Trim, nothing removed, plus play count / loop and automation.
    audio: [
      { strip: [
        { title: 'Output', cls: 'sec-output', fields: [
          { k: 'device', l: 'Device', t: 'device', stack: true, title: 'Device changes apply the next time the cue starts' },
          { k: 'mute', l: 'Mute', t: 'toggle', on: 'MUTED', off: 'Mute', danger: true },
          { k: 'solo', l: 'Solo', t: 'toggle', on: 'SOLO', off: 'Solo', title: 'While any playing cue is soloed, cues that are not soloed are silent' },
        ] },
        { title: 'Input', knobs: [kn('trimDb', 'Trim', -24, 24, { step: 0.5, unit: 'dB', bipolar: true, def: 0, title: 'Input trim. New cues start at −3 dB (room to boost); double-click = 0 dB' })] },
        { title: 'Channels', cls: 'sec-channels', fields: [
          { k: 'channelMode', l: 'Routing', t: 'select', stack: true, opts: { stereo: 'Stereo', swap: 'Swap L/R', mono: 'Mono', left: 'L → both', right: 'R → both', matrix: 'Matrix (levels below)' }, title: 'Channel routing' },
          { k: 'matrix', l: 'Matrix', t: 'matrix', when: (c) => c.channelMode === 'matrix', title: 'How much of each input goes to each output, in dB (-60 = off)' },
          { k: 'invertL', l: 'Ø L', t: 'toggle', on: 'Ø L', off: 'Ø L', title: 'Invert polarity, left' },
          { k: 'invertR', l: 'Ø R', t: 'toggle', on: 'Ø R', off: 'Ø R', title: 'Invert polarity, right' },
        ] },
        { title: 'Level', knobs: [
          kn('volume', 'Volume', -60, 12, { step: 0.5, unit: 'dB', def: 0, size: 'lg', auto: true }),
          kn('pan', 'Pan', -1, 1, { step: 0.01, unit: 'pan', bipolar: true, def: 0 }),
        ], meter: true },
      ] },
      { cols: [
        { title: 'In / out', lw: 78, fields: [
        { k: 'start', l: 'In point', t: 'time' },
        { k: 'end', l: 'Out (0=EOF)', t: 'time' },
        ] },
        { title: 'Play', w: 1.2, lw: 70, fields: [
        { k: 'loops', l: 'Play count', t: 'playcount', title: 'Tick Loop to repeat forever (Devamp or Stop to exit)' },
        { k: 'gainAutoOn', l: 'Gain auto', t: 'check', title: 'Follow the purple gain-automation line (edit it with Gain on the waveform)' },
        ] },
        { title: 'Fades', lw: 62, fields: [
        { k: 'fadeIn', l: 'Fade in', t: 'time' },
        { k: 'fadeOut', l: 'Fade out', t: 'time' },
        ] },
      ] },
      { side: { k: '_wave', t: 'waveform', mode: 'trim', when: isMedia } },
    ],
    afx: [
      { custom: 'afxbar' },
      { strip: [
        { title: 'Vocal denoise', toggle: 'denoiseOn', knobs: [kn('denoise', 'Amount', 0, 100, { step: 1, unit: '%', def: 50, size: 'lg', title: 'Removes steady background noise (hiss, hum, room tone) behind voices. Adds ≈ 21 ms latency once turned up.' })] },
        { title: 'High-pass', toggle: 'hpfOn', knobs: [kn('hpf', 'Freq', 20, 2000, { scale: 'log', step: 1, unit: 'Hz', def: 80 })] },
        { title: 'Low-pass', toggle: 'lpfOn', knobs: [kn('lpf', 'Freq', 500, 20000, { scale: 'log', step: 10, unit: 'Hz', def: 12000 })] },
        { title: 'Equaliser', toggle: 'eqOn', knobs: [
          kn('eqLowFreq', 'Low Hz', 40, 500, { scale: 'log', step: 1, unit: 'Hz', def: 200 }),
          kn('eqLow', 'Low', -15, 15, { step: 0.5, unit: 'dB', bipolar: true, def: 0 }),
          kn('eqMidFreq', 'Mid Hz', 200, 8000, { scale: 'log', step: 10, unit: 'Hz', def: 1000 }),
          kn('eqMid', 'Mid', -15, 15, { step: 0.5, unit: 'dB', bipolar: true, def: 0 }),
          kn('eqMidQ', 'Mid Q', 0.2, 8, { scale: 'log', step: 0.01, def: 0.9 }),
          kn('eqHighFreq', 'High Hz', 2000, 16000, { scale: 'log', step: 10, unit: 'Hz', def: 6000 }),
          kn('eqHigh', 'High', -15, 15, { step: 0.5, unit: 'dB', bipolar: true, def: 0 }),
        ] },
        { title: 'Equaliser 2 (before the first)', toggle: 'eq2On', knobs: [
          kn('eq2LowFreq', 'Low Hz', 40, 500, { scale: 'log', step: 1, unit: 'Hz', def: 200 }),
          kn('eq2Low', 'Low', -15, 15, { step: 0.5, unit: 'dB', bipolar: true, def: 0 }),
          kn('eq2MidFreq', 'Mid Hz', 200, 8000, { scale: 'log', step: 10, unit: 'Hz', def: 1000 }),
          kn('eq2Mid', 'Mid', -15, 15, { step: 0.5, unit: 'dB', bipolar: true, def: 0 }),
          kn('eq2MidQ', 'Mid Q', 0.2, 8, { scale: 'log', step: 0.01, def: 0.9 }),
          kn('eq2HighFreq', 'High Hz', 2000, 16000, { scale: 'log', step: 10, unit: 'Hz', def: 6000 }),
          kn('eq2High', 'High', -15, 15, { step: 0.5, unit: 'dB', bipolar: true, def: 0 }),
        ] },
        { title: 'Compressor', toggle: 'compOn', cls: 'sec-comp', fields: [{ k: 'compSidechain', l: 'Sidechain', t: 'sidechain', title: 'Sidechain: let another cue drive this compressor (e.g. a voice ducking this music). The key cue is used while both play (after its fader).' }], knobs: [
          kn('compThreshold', 'Thresh', -60, 0, { step: 0.5, unit: 'dB', def: -24 }),
          kn('compRatio', 'Ratio', 1, 20, { scale: 'log', step: 0.1, unit: ':1', def: 4 }),
          kn('compAttack', 'Attack', 0.001, 1, { scale: 'log', step: 0.001, unit: 's', def: 0.003 }),
          kn('compRelease', 'Release', 0.01, 1, { scale: 'log', step: 0.01, unit: 's', def: 0.25 }),
          kn('compMakeup', 'Make-up', 0, 24, { step: 0.5, unit: 'dB', def: 0 }),
        ], gr: true },
        // De-esser: detection band HP…LP, dynamic bell cut at Freq/Q when the band exceeds Thresh.
        { title: 'De-esser', toggle: 'deessOn', listen: 'deessListen', knobs: [
          kn('deessThresh', 'Thresh', -60, 0, { step: 0.5, unit: 'dB', def: -30 }),
          kn('deessFreq', 'Freq', 20, 20000, { scale: 'log', step: 10, unit: 'Hz', def: 6500, title: 'Detection and cut frequency: sibilance is detected in a band around here, and that band is turned down' }),
          kn('deessQ', 'Bell Q', 0.3, 10, { scale: 'log', step: 0.01, def: 2, title: 'Width of the bell / notch (higher = narrower)' }),
        ], ds: true },
      ] },
    ],
    vst: [{ custom: 'vst' }],
    vfx: [
      { cols: [
        { title: 'Colour', lw: 84, fields: [
        { k: 'brightness', l: 'Brightness', t: 'range', min: 0, max: 200, step: 1, unit: '%' },
        { k: 'contrast', l: 'Contrast', t: 'range', min: 0, max: 200, step: 1, unit: '%' },
        { k: 'saturate', l: 'Saturation', t: 'range', min: 0, max: 300, step: 1, unit: '%' },
        { k: 'hue', l: 'Hue', t: 'range', min: -180, max: 180, step: 1, unit: '°' },
        ] },
        { title: 'Effects', lw: 84, fields: [
        { k: 'blur', l: 'Blur', t: 'range', min: 0, max: 50, step: 0.5, unit: 'px' },
        { k: 'grayscale', l: 'Greyscale', t: 'range', min: 0, max: 100, step: 1, unit: '%' },
        { k: 'sepia', l: 'Sepia', t: 'range', min: 0, max: 100, step: 1, unit: '%' },
        { k: 'invert', l: 'Invert', t: 'range', min: 0, max: 100, step: 1, unit: '%' },
        { k: '_resetVfx', l: '', t: 'button', label: 'Reset video effects', when: isVisual,
          action: (cues, app) => app.editMany(cues, { brightness: 100, contrast: 100, saturate: 100, hue: 0, blur: 0, grayscale: 0, sepia: 0, invert: 0 }) },
        ] },
      ] },
    ],
  };

  // Text templates: a look to start from (sizes in % of output height).
  const TXT0 = { posX: 0, posY: 0, scaleX: 1, scaleY: 1, rotation: 0, italic: false, letterSpacing: 0, lineHeight: 1.15, outlineOn: false, shadowOn: false };
  const TEXT_TEMPLATES = {
    lower: { desc: 'Name / title strap: left-aligned, bottom of the screen, on a semi-transparent black box', label: 'Lower third', props: { ...TXT0, textMode: 'static', fontSize: 5, bold: true, align: 'left', valign: 'bottom', margin: 7, bgColor: '#000000', bgOpacity: 0.65, textColor: '#ffffff', lineHeight: 1.25 } },
    title: { desc: 'Big centred title with a soft shadow', label: 'Title (centre)', props: { ...TXT0, textMode: 'static', fontSize: 12, bold: true, align: 'center', valign: 'middle', margin: 4, bgOpacity: 0, textColor: '#ffffff', shadowOn: true, shadowColor: '#000000', shadowBlur: 1.2, shadowX: 0.3, shadowY: 0.3 } },
    subtitle: { desc: 'Caption at the bottom, white with a black outline (readable on any picture)', label: 'Subtitle / caption', props: { ...TXT0, textMode: 'static', fontSize: 4.5, bold: true, align: 'center', valign: 'bottom', margin: 6, bgOpacity: 0, textColor: '#ffffff', outlineOn: true, outlineWidth: 0.35, outlineColor: '#000000' } },
    bug: { desc: 'Small corner label, top right, on a box', label: 'Corner bug (top right)', props: { ...TXT0, textMode: 'static', fontSize: 3, bold: true, align: 'right', valign: 'top', margin: 4, bgColor: '#000000', bgOpacity: 0.5, textColor: '#ffffff' } },
    countdown: { desc: 'Live 5-minute countdown, big digits in the centre', label: 'Countdown (5 min)', props: { ...TXT0, textMode: 'countdown', text: '{t}', countFrom: 300, countTo: '', fontSize: 22, bold: true, align: 'center', valign: 'middle', margin: 4, bgOpacity: 0, textColor: '#ffffff', fontFamily: 'Consolas' } },
    startsin: { desc: 'The show starts in + a live 10-minute countdown', label: 'Countdown "Starts in…"', props: { ...TXT0, textMode: 'countdown', text: 'The show starts in\n{t}', countFrom: 600, countTo: '', fontSize: 9, bold: true, align: 'center', valign: 'middle', margin: 4, bgOpacity: 0, textColor: '#ffffff', lineHeight: 1.3 } },
    clock: { desc: 'Live clock (time of day), big digits in the centre', label: 'Clock', props: { ...TXT0, textMode: 'clock', text: '{t}', clockFormat: 'HH:MM:SS', fontSize: 18, bold: true, align: 'center', valign: 'middle', margin: 4, bgOpacity: 0, textColor: '#ffffff', fontFamily: 'Consolas' } },
  };

  function fmtSecs(v) {
    v = Number(v) || 0;
    if (v < 60) return String(Math.round(v * 100) / 100);
    const m = Math.floor(v / 60), s = (v % 60).toFixed(2).padStart(5, '0');
    return `${m}:${s}`;
  }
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

  class Inspector {
    constructor(app) {
      this.app = app;
      this.tab = 'basics';
      this.tabsEl = document.getElementById('tabs');
      this.body = document.getElementById('tabBody');
      this.live = [];
      this.waves = [];
      this.listening = null;
      window.addEventListener('keydown', (e) => this.captureHotkey(e), true);
    }

    editSet() {
      const sel = this.app.selectedCues();
      const out = [...sel];
      for (const c of sel) if (c.type === 'group') for (const d of M.descendants(c)) if (!out.includes(d)) out.push(d);
      return { sel, all: out };
    }

    render() {
      const app = this.app;
      const { sel, all } = this.editSet();
      this.live = [];
      this.waves.forEach(w => w.destroy());
      this.waves = [];
      this.tabsEl.innerHTML = '';
      this.body.innerHTML = '';
      // In a cart on the Edit page, the square and the cart itself get their own tabs.
      const cartCtx = app.view === 'cart' && app.page === 'edit' ? app.cartView : null;
      const avail = new Set();
      if (cartCtx) { avail.add('cartgrid'); if (cartCtx.sel != null) avail.add('square'); }
      all.forEach(c => T(c).tabs.forEach(t => avail.add(t)));
      const order = [...(cartCtx ? ['square', 'cartgrid'] : []), ...M.ALL_TABS];
      if (!avail.has(this.tab)) this.tab = cartCtx ? (avail.has('square') ? 'square' : 'cartgrid') : 'basics';
      for (const t of order) {
        if (cartCtx && (t === 'square' || t === 'cartgrid') && !avail.has(t)) continue;
        const b = h('button', { class: (t === this.tab ? 'active' : '') + (t === 'square' || t === 'cartgrid' ? ' carttab' : ''), onclick: () => { this.tab = t; this.render(); } }, M.TAB_LABELS[t]);
        b.disabled = !avail.has(t);
        this.tabsEl.append(b);
      }
      const info = sel.length === 0 ? '' : sel.length === 1 ? Icon.label(T(sel[0]).icon, `${sel[0].number ? 'Cue ' + sel[0].number + ' · ' : ''}${sel[0].name}`, 14) : `${sel.length} cues selected${all.length > sel.length ? ` (+${all.length - sel.length} in groups)` : ''}`;
      this.tabsEl.append(h('span', { class: 'sel-info' }, info));

      if (this.tab === 'square') { this.body.append(this.squarePanel(cartCtx)); return; }
      if (this.tab === 'cartgrid') { this.body.append(this.cartPanel(cartCtx)); return; }
      if (!sel.length) { this.body.append(h('div', { class: 'ins-empty' }, cartCtx ? 'Click a square to edit it.' : 'Select a cue to edit it. Drop media files on the list to create cues.')); return; }

      const main = h('div', { class: 'ins-main' });
      let side = null;
      for (const block of SCHEMA[this.tab]) {
        if (block.custom === 'vst') { main.append(this.vstPanel(sel, all)); continue; }
        if (block.custom === 'afxbar') { main.append(this.afxBar(all)); continue; }
        if (block.side) {
          const f = block.side;
          if (sel.length === 1 && f.when(sel[0])) side = this.field(f, [sel[0]]);
          continue;
        }
        if (block.strip) { const s = this.strip(block.strip, all); if (s) { if (this.tab === 'afx' && this.bypassed) s.classList.add('bypassed'); main.append(s); } continue; }
        if (block.cols) { const c = this.columns(block, sel, all); if (c) main.append(c); continue; }
        const grid = h('div', { class: 'ins-grid', style: `grid-template-columns: repeat(${block.grid}, minmax(0, 1fr));${block.width ? `width:${block.width}px` : ''}` });
        for (const f of block.fields) {
          const cues = this.applicable(f, sel, all);
          if (cues) grid.append(this.field(f, cues));
        }
        if (grid.children.length) main.append(grid);
      }
      if (side) {
        main.classList.add('narrow');
        if (this.tab === 'audio') { main.style.width = '700px'; main.classList.add('tab-audio'); } // level/trim strip + fields beside the waveform
        if (this.tab === 'time') main.style.width = '680px'; // three columns beside the waveform
        this.body.append(h('div', { class: 'ins-split' }, main, h('div', { class: 'ins-side' }, side)));
      } else this.body.append(main);
    }

    // Aligned columns: each column has a title and its fields stacked with right-aligned labels of one width.
    // A column with nothing that applies to the selection is left out (the others share the space).
    columns(block, sel, all) {
      const wrap = h('div', { class: 'ins-cols' }), widths = [];
      for (const col of block.cols) {
        const fields = col.fields.map(f => [f, this.applicable(f, sel, all)]).filter(([, c]) => c);
        if (!fields.length) continue;
        const el = h('div', { class: 'ins-col', style: `--lw:${col.lw || block.lw || 92}px` }, h('div', { class: 'ins-col-h' }, col.title));
        for (const [f, c] of fields) {
          const fe = this.field(f, c);
          fe.style.gridColumn = ''; fe.style.gridRow = '';
          if (f.rows) { fe.classList.add('tall'); fe.style.height = `${f.rows * 29 - 3}px`; }
          el.append(fe);
        }
        wrap.append(el); widths.push(`minmax(0, ${col.w || 1}fr)`);
      }
      if (!widths.length) return null;
      wrap.style.gridTemplateColumns = widths.join(' ');
      return wrap;
    }

    // Cues a field applies to: has the property (or virtual) and passes `when`.
    applicable(f, sel, all) {
      const pool = ['name', 'notes', 'color', 'armed'].includes(f.k) ? sel : all;
      if (f.single && sel.length !== 1) return null;
      const cues = pool.filter(c => (f.k.startsWith('_') || f.t === 'info' || f.k in c) && (!f.when || f.when(c)));
      return cues.length ? cues : null;
    }

    // Audio Effects: bypass the whole built-in chain (like the VST chain bypass); settings are kept.
    afxBar(all) {
      const app = this.app, cues = all.filter(c => 'afxBypass' in c);
      if (!cues.length) return h('span');
      const on = cues.some(c => c.afxBypass);
      const b = h('button', { class: 'afx-bypass' + (on ? ' on' : ''), title: 'Bypass every built-in effect of this cue at once (denoise, filters, EQ, compressor, de-esser). Their settings are kept.' }, Icon.label('power', on ? 'ALL EFFECTS BYPASSED — click to restore' : 'Bypass all effects'));
      b.addEventListener('click', () => { app.editMany(cues, { afxBypass: !on }); this.render(); });
      this.bypassed = on;
      return h('div', { class: 'afx-bar' }, b, h('span', { class: 'dim' }, on ? 'The cue plays with no built-in effects (VST3 inserts have their own bypass).' : ''));
    }

    // ---------- knob channel strips ----------
    strip(sections, all) {
      const app = this.app;
      const wrap = h('div', { class: 'strip' });
      for (const sec of sections) {
        const keys = [...(sec.knobs || []).map(k => k.k), ...(sec.fields || []).map(f => f.k)];
        const cues = all.filter(c => keys.some(k => k in c));
        if (!cues.length) continue;
        const el = h('div', { class: 'strip-sec' + (sec.cls ? ' ' + sec.cls : '') });
        const head = h('div', { class: 'strip-head' }, h('span', {}, sec.title));
        if (sec.toggle) {
          const on = !!cues[0][sec.toggle];
          const btn = h('button', { class: 'pwr' + (on ? ' on' : ''), title: on ? 'On (click to bypass)' : 'Bypassed (click to enable)' }, Icon('power', 13));
          btn.addEventListener('click', () => { app.editMany(cues, { [sec.toggle]: !cues[0][sec.toggle] }); this.render(); });
          head.append(btn);
          el.classList.toggle('off', !on);
        }
        if (sec.listen) {
          // Listen: hear only what the detector is picking up (band at Freq / Q).
          const lon = !!cues[0][sec.listen];
          const lb = h('button', { class: 'pwr listen' + (lon ? ' on' : ''), title: lon ? 'Listening to the detected band — click to hear the normal (de-essed) sound' : 'Listen: hear only the band the de-esser detects (to tune Freq / Q by ear)' }, Icon('headphones', 13));
          lb.addEventListener('click', () => { const nv = !cues[0][sec.listen]; app.editMany(cues, nv ? { [sec.listen]: true, [sec.toggle]: true } : { [sec.listen]: false }); this.render(); });
          head.append(lb);
        }
        el.append(head);
        const body = h('div', { class: 'strip-body' + (sec.fields && !sec.knobs ? ' col' : '') });
        for (const f of sec.fields || []) body.append(this.field(f, cues));
        for (const k of sec.knobs || []) body.append(this.knob(k, cues));
        if (sec.meter) body.append(this.vmeter(cues[0], 'level'));
        if (sec.gr) body.append(this.vmeter(cues[0], 'gr'));
        if (sec.ds) body.append(this.vmeter(cues[0], 'ds'));
        el.append(body);
        wrap.append(el);
      }
      return wrap.children.length ? wrap : null;
    }

    knob(def, cues) {
      const app = this.app;
      const vals = cues.map(c => c[def.k]);
      const mixed = vals.some(v => v !== vals[0]);
      // Volume under gain automation: the knob follows the automation live and is locked.
      const automated = (c) => def.auto && c.gainAutoOn && c.gainAuto && c.gainAuto.length;
      const k = createKnob({ ...def, label: def.l, value: vals[0], mixed, onInput: (v) => app.editMany(cues, { [def.k]: v }),
        locked: () => automated(cues[0]) ? 'Volume follows the gain automation — untick “Gain auto” to set it by hand' : false });
      let last = vals[0];
      this.live.push(() => {
        const c = cues[0];
        let nv = c[def.k];
        if (automated(c)) {
          const run = app.rs.get(c.id);
          nv = run && run.hasG ? Math.round(run.levelDb * 10) / 10 : M.autoDb(c.gainAuto, c.start || 0);
        }
        k.el.classList.toggle('auto', !!automated(c));
        if (nv !== last) { last = nv; k.set(nv); }
      });
      return k.el;
    }

    vmeter(cue, kind) {
      const app = this.app;
      const bar = h('div', { class: 'vm-fill' });
      const txt = h('div', { class: 'vm-txt' });
      const el = h('div', { class: 'vmeter ' + kind, title: kind === 'gr' ? 'Gain reduction' : 'Output level' }, h('div', { class: 'vm-track' }, bar), txt);
      this.live.push(() => {
        const run = app.rs.get(cue.id);
        if (kind === 'gr' || kind === 'ds') {
          const gr = !run ? 0 : kind === 'ds' ? run.ds : run.gr; // dB of reduction (positive)
          bar.style.height = `${Math.min(100, gr / 24 * 100)}%`;
          txt.textContent = gr > 0.05 ? `-${gr.toFixed(1)}` : 'GR';
        } else {
          const peak = run ? run.peak : null;
          const db = peak ? 20 * Math.log10(peak) : -60;
          bar.style.height = `${Math.max(0, Math.min(100, (db + 60) / 60 * 100))}%`;
          txt.textContent = peak ? (db > -60 ? db.toFixed(0) : '-∞') : '';
        }
      });
      return el;
    }

    // ---------- fields ----------
    field(f, cues) {
      const app = this.app;
      if (f.t === 'waveform') {
        const wv = new WaveformView(app, cues[0], { mode: f.mode });
        this.waves.push(wv);
        this.live.push(() => wv.tick());
        return wv.el;
      }
      if (f.t === 'knob') return this.knob(f, cues);
      const vals = cues.map(c => c[f.k]);
      const mixed = vals.some(v => JSON.stringify(v) !== JSON.stringify(vals[0]));
      const v = vals[0];
      const set = (val, rerender = false) => { app.editMany(cues, { [f.k]: val }); if (rerender) this.render(); };

      if (f.t === 'toggle') {
        const b = h('button', { class: 'tgl' + (v ? ' on' : '') + (f.danger ? ' danger' : '') + (mixed ? ' mixed' : ''), title: f.title || f.l }, v ? f.on : f.off);
        b.addEventListener('click', () => { const nv = !cues[0][f.k]; set(nv); b.classList.toggle('on', nv); b.textContent = nv ? f.on : f.off; });
        this.live.push(() => { const nv = !!cues[0][f.k]; if (b.classList.contains('on') !== nv) { b.classList.toggle('on', nv); b.textContent = nv ? f.on : f.off; } });
        return b;
      }

      const ctl = h('div', { class: 'ctl' });
      const wrap = h('div', { class: 'fld' + (f.stack ? ' stack' : ''), style: `${f.span ? `grid-column: span ${f.span};` : ''}${f.rows ? `grid-row: span ${f.rows};` : ''}` },
        h('label', { title: f.title || '' }, f.l), ctl);
      if (f.title) wrap.title = f.title;

      switch (f.t) {
        case 'info': ctl.append(h('span', { class: 'info' }, f.value(cues[0]))); break;
        case 'text': {
          const i = h('input', { type: 'text', value: mixed ? '' : (v ?? ''), placeholder: mixed ? '— mixed —' : (f.placeholder || '') });
          i.addEventListener('change', () => set(i.value, f.k === 'number'));
          ctl.append(i); break;
        }
        case 'textarea': {
          const i = h('textarea', { placeholder: mixed ? '— mixed —' : (typeof f.placeholder === 'function' ? f.placeholder(cues[0]) : (f.placeholder || '')) });
          i.value = mixed ? '' : (v ?? '');
          i.addEventListener('input', () => set(i.value));
          ctl.append(i); break;
        }
        case 'num': {
          const i = h('input', { type: 'number', class: 'num', min: f.min, max: f.max, step: f.step, value: mixed ? '' : v, placeholder: mixed ? '—' : '' });
          i.addEventListener('change', () => { const n = parseFloat(i.value); if (!isNaN(n)) set(n); });
          ctl.append(i); break;
        }
        case 'playcount': {
          // Count of plays, plus a Loop box: ticked = infinite (loops 0), unticked restores the last count.
          const inf = !mixed && v === 0;
          const i = h('input', { type: 'number', class: 'num', min: 1, max: 9999, step: 1, value: inf ? '' : (mixed ? '' : v), placeholder: inf ? '∞' : (mixed ? '—' : '') });
          i.disabled = inf;
          const box = h('input', { type: 'checkbox', title: 'Loop forever' });
          box.checked = inf; box.indeterminate = mixed && vals.some(x => x === 0);
          i.addEventListener('change', () => { const n = Math.max(1, parseInt(i.value, 10) || 1); cues.forEach(c => { c.loopsPrev = n; }); set(n); });
          box.addEventListener('change', () => {
            if (box.checked) { cues.forEach(c => { if (c.loops > 0) c.loopsPrev = c.loops; }); app.editMany(cues, { loops: 0 }); }
            else cues.forEach(c => app.editMany([c], { loops: c.loopsPrev || 1 }));
            this.render();
          });
          ctl.append(i, h('label', { class: 'inl' }, box, ' Loop ∞'));
          break;
        }
        case 'slices': { // rows of start, end (0 = to the end of the file), count (0 = forever, last row only); the whole list is saved on every change
          if (cues.length !== 1) { ctl.append(h('span', { class: 'dim' }, '— select one cue —')); break; }
          const cur = Array.isArray(cues[0].slices) ? cues[0].slices.map(s => ({ ...s })) : [];
          const save = (list) => { set(list.length ? list : undefined, true); };
          const box = h('div', { style: 'display:grid;grid-template-columns:1fr 1fr 56px auto;gap:4px;align-items:center' });
          if (cur.length) box.append(h('span', { class: 'dim' }, 'Start s'), h('span', { class: 'dim' }, 'End s (0 = EOF)'), h('span', { class: 'dim' }, 'Plays (0 = ∞)'), h('span', {}));
          const num = (i, key, min, step) => { const n = h('input', { type: 'number', class: 'num', min, step, value: cur[i][key] ?? (key === 'loops' ? 1 : 0) }); n.addEventListener('change', () => { const x = parseFloat(n.value); if (isNaN(x) || x < min) { n.value = cur[i][key] ?? 0; return; } cur[i][key] = key === 'loops' ? Math.round(x) : x; save(cur); }); return n; };
          cur.forEach((s, i) => box.append(num(i, 'start', 0, 0.1), num(i, 'end', 0, 0.1), num(i, 'loops', 0, 1), h('button', { class: 'sbtn', title: 'Remove this slice', onclick: () => { cur.splice(i, 1); save(cur); } }, '×')));
          box.append(h('button', { class: 'sbtn', style: 'grid-column:1/-1', onclick: () => { cur.push({ start: 0, end: 0, loops: 1 }); save(cur); } }, 'Add slice'));
          ctl.append(box); break;
        }
        case 'matrix': { // 2 inputs x 2 outputs, dB each; the whole array is saved on every change
          const cur = Array.isArray(cues[0].matrix) && cues[0].matrix.length === 4 ? [...cues[0].matrix] : [0, -60, -60, 0];
          const cell = (i, lab) => { const n = h('input', { type: 'number', class: 'num', min: -60, max: 12, step: 0.5, value: cur[i], title: lab }); n.addEventListener('change', () => { const x = parseFloat(n.value); if (isNaN(x)) { n.value = cur[i]; return; } cur[i] = Math.max(-60, Math.min(12, x)); n.value = cur[i]; set([...cur]); }); return n; };
          ctl.append(h('div', { style: 'display:grid;grid-template-columns:auto 1fr 1fr;gap:4px;align-items:center' },
            h('span', {}), h('span', { class: 'dim' }, 'Out L'), h('span', { class: 'dim' }, 'Out R'),
            h('span', { class: 'dim' }, 'In L'), cell(0, 'Left in to left out (dB)'), cell(1, 'Left in to right out (dB)'),
            h('span', { class: 'dim' }, 'In R'), cell(2, 'Right in to left out (dB)'), cell(3, 'Right in to right out (dB)')));
          break;
        }
        case 'range': {
          const r = h('input', { type: 'range', min: f.min, max: f.max, step: f.step, value: mixed ? (f.min + f.max) / 2 : v });
          const n = h('input', { type: 'number', class: 'num', min: f.min, max: f.max, step: f.step, value: mixed ? '' : v, placeholder: mixed ? '—' : '' });
          r.addEventListener('input', () => { n.value = r.value; set(parseFloat(r.value)); });
          n.addEventListener('change', () => { const x = parseFloat(n.value); if (!isNaN(x)) { r.value = x; set(x); } });
          r.title = 'Double-click to reset';
          r.addEventListener('dblclick', () => { const d = M.createCue(cues[0].type)[f.k]; if (d !== undefined) { r.value = d; n.value = d; set(d); } });
          ctl.append(r, n);
          if (f.unit) ctl.append(h('span', { class: 'unit' }, f.unit));
          break;
        }
        case 'check': {
          const i = h('input', { type: 'checkbox' });
          i.checked = !!v; i.indeterminate = mixed;
          i.addEventListener('change', () => set(i.checked, true));
          ctl.append(i); break;
        }
        case 'transition': {
          // One fixed row: [✓] + duration. The duration is always there (dimmed when off), so nothing moves.
          wrap.classList.add('trans');
          const box = h('input', { type: 'checkbox' });
          box.checked = !!v; box.indeterminate = mixed;
          const tv = cues[0][f.tk];
          const i = h('input', { type: 'text', class: 'num', value: fmtSecs(tv), title: 'Transition time — seconds, or m:ss' });
          const sync = () => { const on = !!cues[0][f.k]; box.checked = on; i.disabled = !on; wrap.classList.toggle('on', on); };
          box.addEventListener('change', () => { app.editMany(cues, { [f.k]: box.checked }); sync(); });
          i.addEventListener('change', () => { const s = M.parseTime(i.value); if (!isNaN(s) && s > 0) app.editMany(cues, { [f.tk]: s }); i.value = fmtSecs(cues[0][f.tk]); });
          sync();
          this.live.push(() => { if (!ctl.contains(document.activeElement) || document.activeElement === box) sync(); });
          ctl.append(box, i, h('span', { class: 'unit' }, 's'));
          break;
        }
        case 'select': {
          const s = h('select');
          if (mixed) s.append(h('option', { value: '__mixed' }, '— mixed —'));
          for (const [k, label] of Object.entries(typeof f.opts === 'function' ? f.opts(app) : f.opts)) s.append(h('option', { value: k }, label));
          s.value = mixed ? '__mixed' : v;
          s.addEventListener('change', () => { if (s.value !== '__mixed') set(s.value, true); });
          ctl.append(s); break;
        }
        case 'color': {
          const i = h('input', { type: 'color', value: mixed ? '#000000' : v });
          i.addEventListener('input', () => set(i.value));
          ctl.append(i); break;
        }
        case 'time': {
          const i = h('input', { type: 'text', class: 'num', value: mixed ? '' : fmtSecs(v), placeholder: mixed ? '—' : '0', title: 'Seconds, or m:ss' });
          i.addEventListener('change', () => { const s = M.parseTime(i.value); if (!isNaN(s) && s >= 0) set(s, true); else i.value = fmtSecs(v); });
          ctl.append(i, h('span', { class: 'unit' }, 's'));
          break;
        }
        case 'file': {
          const missing = cues.length === 1 && app.missing.has(cues[0].id);
          const p = h('span', { class: 'path' + (missing ? ' missing' : ''), title: mixed ? '' : (missing ? 'FILE NOT FOUND: ' : '') + v }, mixed ? '— multiple files —' : (v ? '‎' + v : '(no file)'));
          const b = h('button', { class: 'btn', onclick: async () => {
            const file = await sp.pickFile(); if (!file) return;
            await app.replaceFile(cues, file); this.render();
          } }, 'Replace…');
          ctl.append(p, b);
          break;
        }
        case 'target': {
          const s = h('select');
          const allowAll = cues.every(c => c.type === 'stop' || c.type === 'pause');
          s.append(h('option', { value: '' }, allowAll ? '(all cues)' : '(none)'));
          for (const { cue, depth } of M.flatten(app.show.cues, true)) {
            if (cues.some(c => c.id === cue.id)) continue;
            s.append(h('option', { value: cue.id }, `${'  '.repeat(depth)}${cue.number ? cue.number + ' · ' : ''}${cue.name} (${T(cue).label})`));
          }
          if (mixed) s.prepend(h('option', { value: '__mixed' }, '— mixed —'));
          s.value = mixed ? '__mixed' : (v || '');
          s.addEventListener('change', () => { if (s.value !== '__mixed') set(s.value); app.renderList(); });
          ctl.append(s); break;
        }
        case 'output': {
          const s = h('select');
          if (mixed) s.append(h('option', { value: '__mixed' }, '— mixed —'));
          for (const o of app.show.settings.outputs) s.append(h('option', { value: o.id }, o.name));
          s.value = mixed ? '__mixed' : v;
          s.addEventListener('change', () => { if (s.value !== '__mixed') set(s.value); });
          ctl.append(s, h('button', { class: 'btn', title: 'Edit video outputs', onclick: () => app.openSettings('outputs') }, Icon('gear', 14)));
          break;
        }
        case 'device': {
          const s = h('select');
          if (mixed) s.append(h('option', { value: '__mixed' }, '— mixed —'));
          const def = app.audioDevices.find(d => d.deviceId === app.show.settings.defaultDevice);
          s.append(h('option', { value: '' }, `Show default (${def ? def.label : 'System default'})`));
          for (const d of app.audioDevices) if (d.deviceId !== 'default') s.append(h('option', { value: d.deviceId }, d.label || 'Audio device'));
          s.value = mixed ? '__mixed' : (v || '');
          s.addEventListener('change', () => { if (s.value !== '__mixed') set(s.value); });
          ctl.append(s); break;
        }
        case 'hotkey': {
          const b = h('button', { class: 'btn hotkey-btn' }, mixed ? '— mixed —' : (v || 'Click, then press a key'));
          b.addEventListener('click', () => { this.listening = { cues, btn: b }; b.classList.add('listening'); b.textContent = 'Press a key… (Esc cancels)'; });
          ctl.append(b, h('button', { class: 'btn', onclick: () => set('', true) }, 'Clear'));
          break;
        }
        case 'button':
          ctl.append(h('button', { class: 'btn', onclick: () => { f.action(cues, app); this.render(); } }, f.label));
          break;
        case 'timeradj': {
          // −1:00 −0:10 +0:10 +1:00 and Restart. Live on a running timer; on a stopped one they edit "From".
          const c = cues[0], row = h('div', { class: 'tadj' });
          for (const [lab, s] of [['−1m', -60], ['−10s', -10], ['+10s', 10], ['+1m', 60]])
            row.append(h('button', { class: 'btn', title: `${s > 0 ? 'Add' : 'Take off'} ${Math.abs(s) >= 60 ? '1 minute' : Math.abs(s) + ' seconds'}`, onclick: () => app.timerAdd(c, s) }, lab));
          const rs = h('button', { class: 'btn', title: 'Start counting again from the top (running timer only)', onclick: () => app.pb('restartTimer', { id: c.id }) }, Icon('reset', 13));
          row.append(rs);
          const sync = () => { const live = !!app.rs.get(c.id); rs.disabled = !live; row.classList.toggle('live', live); };
          sync(); this.live.push(sync);
          ctl.append(row); break;
        }
        case 'font': {
          // Installed fonts (typed names work too, e.g. a font installed later).
          const listId = 'spFonts';
          const i = h('input', { type: 'text', value: mixed ? '' : (v ?? ''), placeholder: mixed ? '— mixed —' : 'Font name', list: listId });
          i.addEventListener('change', () => { if (i.value.trim()) set(i.value.trim()); });
          i.style.fontFamily = `'${v}', 'Segoe UI', sans-serif`;
          if (!document.getElementById(listId)) {
            const dl = h('datalist', { id: listId });
            document.body.append(dl);
            sp.listFonts().then(fonts => { for (const n of fonts) dl.append(h('option', { value: n })); });
          }
          ctl.append(i); break;
        }
        case 'template': {
          // A template sets a ready-made look (size, alignment, position, box, outline / shadow, live clock…).
          // Everything stays editable afterwards; the menu shows which one was applied last.
          const cur = mixed ? '' : (cues[0].textTemplate || '');
          const s = h('select', { title: (TEXT_TEMPLATES[cur] || {}).desc || 'Pick a ready-made look: it sets size, alignment, position, box, outline / shadow (or a live clock / countdown). Everything stays editable.' },
            h('option', { value: '' }, 'Choose a look…'),
            ...Object.entries(TEXT_TEMPLATES).map(([k, t]) => h('option', { value: k, title: t.desc }, t.label)));
          s.value = cur;
          s.addEventListener('change', () => { const t = TEXT_TEMPLATES[s.value]; if (t) { app.editMany(cues, { ...t.props, textTemplate: s.value }); app.toast(`Template "${t.label}" applied: ${t.desc}`); this.render(); } });
          ctl.append(s); break;
        }
        case 'sidechain': {
          const s = h('select', { class: 'sc-sel' });
          if (mixed) s.append(h('option', { value: '__mixed' }, '— mixed —'));
          s.append(h('option', { value: '' }, 'Own signal'));
          for (const { cue } of M.flatten(app.show.cues, true)) {
            if (cues.some(c => c.id === cue.id) || !(cue.type === 'audio' || cue.type === 'video')) continue;
            s.append(h('option', { value: cue.id }, `Key: ${cue.number ? cue.number + ' · ' : ''}${cue.name}`));
          }
          s.value = mixed ? '__mixed' : (v || '');
          s.addEventListener('change', () => { if (s.value !== '__mixed') set(s.value); });
          ctl.append(s); break;
        }
        case 'children': {
          ctl.append(this.childOrder(cues[0]));
          break;
        }
        case 'thumb': {
          const th = app.thumbFor(cues[0]);
          ctl.append(th ? h('img', { class: 'ins-thumb', src: th, alt: '' }) : h('span', { class: 'info' }, '—'));
          break;
        }
      }
      if (mixed && ctl.firstChild && ctl.firstChild.classList) ctl.firstChild.classList.add('mixed');
      // Keep controls in step with edits made elsewhere (waveform handles, cart, OSC…).
      if (!mixed && ['text', 'num', 'range', 'check', 'select', 'time', 'color'].includes(f.t)) {
        let last = v;
        this.live.push(() => {
          const nv = cues[0][f.k];
          if (nv === last || ctl.contains(document.activeElement)) return;
          last = nv;
          for (const el of ctl.querySelectorAll('input,select')) {
            if (el.type === 'checkbox') el.checked = !!nv;
            else el.value = f.t === 'time' ? fmtSecs(nv) : (nv ?? '');
          }
        });
      }
      return wrap;
    }

    // Group children in play order: drag a row (or ↑ ↓) to reorder — same as the cue list.
    childOrder(group) {
      const app = this.app, list = h('div', { class: 'grp-list' });
      const move = (from, to) => {
        if (to < 0 || to >= group.children.length || from === to) return;
        app.snapshot('Reorder group');
        const [c] = group.children.splice(from, 1); group.children.splice(to, 0, c);
        app.afterStructure();
      };
      if (!group.children.length) list.append(h('div', { class: 'dim' }, 'Empty — drag cues into the group in the list.'));
      group.children.forEach((c, i) => {
        const row = h('div', { class: 'grp-row', draggable: 'true' },
          h('span', { class: 'grp-n' }, String(i + 1)), h('span', { class: 'grp-h' }, '⠿'),
          h('span', { class: 'grp-name', title: c.name }, Icon.label(M.TYPES[c.type].icon, `${c.number ? c.number + ' · ' : ''}${c.name}`, 13)),
          h('button', { class: 'btn', title: 'Earlier', disabled: i === 0, onclick: () => move(i, i - 1) }, '↑'),
          h('button', { class: 'btn', title: 'Later', disabled: i === group.children.length - 1, onclick: () => move(i, i + 1) }, '↓'));
        row.addEventListener('dragstart', (e) => { e.stopPropagation(); e.dataTransfer.setData('application/x-sp-grp', String(i)); e.dataTransfer.effectAllowed = 'move'; });
        row.addEventListener('dragover', (e) => { if (!e.dataTransfer.types.includes('application/x-sp-grp')) return; e.preventDefault(); e.stopPropagation(); row.classList.add('drop'); });
        row.addEventListener('dragleave', () => row.classList.remove('drop'));
        row.addEventListener('drop', (e) => { const d = e.dataTransfer.getData('application/x-sp-grp'); if (d === '') return; e.preventDefault(); e.stopPropagation(); move(+d, i); });
        list.append(row);
      });
      return list;
    }

    // ---------- cart square / cart settings ----------
    squarePanel(cv) {
      const sqs = cv.selectedSquares();
      if (sqs.length > 1) return this.multiSquarePanel(cv, sqs);
      const app = this.app, i = cv.sel, cart = cv.cart;
      const b = cart.buttons[i] || null;
      const cue = b && app.find(b.cueId);
      const grid = h('div', { class: 'ins-grid', style: 'grid-template-columns: repeat(4, minmax(0,1fr))' });
      const fld = (label, ctl, span = 1) => h('div', { class: 'fld', style: `grid-column: span ${span}` }, h('label', {}, label), h('div', { class: 'ctl' }, ctl));
      const cueSel = h('select', { onchange: () => { cv.assign(i, cueSel.value); this.render(); } },
        h('option', { value: '' }, '(empty square)'),
        ...M.flatten(app.show.cues, true).map(({ cue: c, depth }) =>
          h('option', { value: c.id }, `${'  '.repeat(depth)}${c.number ? c.number + ' · ' : ''}${c.name} (${M.TYPES[c.type].label})`)));
      cueSel.value = cue ? cue.id : '';
      grid.append(fld(`Square ${i + 1}`, cueSel, 2));
      if (!cue) { return h('div', { class: 'ins-main' }, grid, h('div', { class: 'ins-hint' }, 'Pick a cue, or drag a cue / media file onto the square.')); }
      const upd = (props) => { app.snapshot('Edit square', 'sq:' + cart.id + ':' + i + ':' + Object.keys(props).join()); Object.assign(cart.buttons[i], props); app.markDirty(); app.refreshCarts(); };
      const label = h('textarea', { placeholder: cue.name, rows: 2 }); label.value = b.label || '';
      label.addEventListener('input', () => upd({ label: label.value }));
      const mode = h('select', { onchange: () => upd({ mode: mode.value }) }, ...Object.entries(CartView.MODES).map(([k, v]) => h('option', { value: k }, v)));
      mode.value = b.mode || 'toggle';
      grid.append(fld('Click does', mode, 2), h('div', { class: 'fld', style: 'grid-column: span 2; grid-row: span 2' }, h('label', {}, 'Label'), h('div', { class: 'ctl' }, label)));
      grid.append(fld('Colour', this.colorPicker(b.color, (c) => { upd({ color: c }); }), 2));
      const lk = h('input', { type: 'checkbox', title: 'When the cue on this square ends, the next square starts (the last square links to the first)' });
      lk.checked = !!cue.linkNext; lk.addEventListener('change', () => { app.editMany([cue], { linkNext: lk.checked }); app.refreshCarts(); });
      grid.append(fld('Link to next', h('label', { class: 'inl' }, lk, ' then play the next square'), 2));
      grid.append(h('div', { class: 'fld', style: 'grid-column: span 4' }, h('label', {}, ''), h('div', { class: 'ctl' },
        h('button', { class: 'btn', onclick: () => { app.selectCue(cue.id); this.tab = 'basics'; this.render(); } }, `Edit cue ${cue.number || ''} settings →`),
        h('button', { class: 'btn', onclick: () => { app.setView('list'); app.setPlayhead(cue.id); } }, Icon.label('list', 'Show in list')),
        h('button', { class: 'btn', onclick: () => { cv.assign(i, ''); this.render(); } }, Icon.label('x', 'Clear square')))));
      return h('div', { class: 'ins-main' }, grid);
    }

    // Several squares selected (Ctrl/Shift-click): colour, click behaviour and clear apply to all.
    multiSquarePanel(cv, sqs) {
      const app = this.app, cart = cv.cart;
      const assigned = sqs.filter(i => cart.buttons[i] && app.find(cart.buttons[i].cueId));
      const fld = (label, ctl, span = 1) => h('div', { class: 'fld', style: `grid-column: span ${span}` }, h('label', {}, label), h('div', { class: 'ctl' }, ctl));
      const upd = (props) => { app.snapshot('Edit squares', 'sqm:' + Object.keys(props).join()); assigned.forEach(i => Object.assign(cart.buttons[i], props)); app.markDirty(); app.refreshCarts(); };
      const modes = assigned.map(i => cart.buttons[i].mode || 'toggle');
      const mode = h('select', { onchange: () => { if (mode.value !== '__mixed') upd({ mode: mode.value }); } },
        ...(new Set(modes).size > 1 ? [h('option', { value: '__mixed' }, '— mixed —')] : []),
        ...Object.entries(CartView.MODES).map(([k, v]) => h('option', { value: k }, v)));
      mode.value = new Set(modes).size > 1 ? '__mixed' : (modes[0] || 'toggle');
      const colors = assigned.map(i => cart.buttons[i].color || '');
      const grid = h('div', { class: 'ins-grid', style: 'grid-template-columns: repeat(4, minmax(0,1fr))' },
        h('div', { class: 'fld', style: 'grid-column: span 4' }, h('label', {}, ''), h('div', { class: 'ctl' },
          h('span', { class: 'info' }, `${sqs.length} squares selected (${assigned.length} with cues) — the cue tabs edit all ${assigned.length} cues at once. Ctrl-click adds/removes, Shift-click selects a range.`))),
        fld('Click does', mode, 2),
        fld('Colour', this.colorPicker(new Set(colors).size === 1 ? colors[0] : null, (c) => upd({ color: c })), 2),
        h('div', { class: 'fld', style: 'grid-column: span 4' }, h('label', {}, ''), h('div', { class: 'ctl' },
          h('button', { class: 'btn', onclick: () => { app.snapshot('Clear squares'); sqs.forEach(i => delete cart.buttons[i]); cv.multi = null; cv.sel = null; app.markDirty(); app.refreshCarts(); this.render(); } }, Icon.label('x', `Clear ${sqs.length} squares`)))));
      return h('div', { class: 'ins-main' }, grid);
    }

    cartPanel(cv) {
      const app = this.app, cart = cv.cart;
      const fb = cart.feedback;
      const grid = h('div', { class: 'ins-grid', style: 'grid-template-columns: repeat(4, minmax(0,1fr))' });
      const fld = (label, ctl, span = 1) => h('div', { class: 'fld', style: `grid-column: span ${span}` }, h('label', {}, label), h('div', { class: 'ctl' }, ...[].concat(ctl)));
      const save = () => { app.markDirty(); app.refreshCarts(); };
      const snap = (what) => app.snapshot('Cart settings', 'cart:' + cart.id + ':' + what);
      const name = h('input', { type: 'text', value: cart.name, onchange: () => { snap('name'); cart.name = name.value || 'Cart'; save(); } });
      const size = (key) => { const max = key === 'cols' ? 24 : 16; const s = h('select', { onchange: () => { snap(key); const nv = parseInt(s.value, 10);
          // Changing the column count keeps every tile on its row / column (no reflow); tiles that no longer fit move to free squares.
          if (key === 'cols') { const oc = cart.cols, nb = {}, extra = []; for (const [k, b] of Object.entries(cart.buttons)) { const r = Math.floor(+k / oc), c = +k % oc; if (c < nv) nb[r * nv + c] = b; else extra.push(b); }
            // tiles that no longer fit their column go to the first free squares (adding rows if needed) — none are lost
            let k = 0; for (const b of extra) { while (nb[k]) k++; nb[k] = b; } cart.buttons = nb; const last = Math.max(-1, ...Object.keys(nb).map(Number)); if (last >= nv * cart.rows) cart.rows = Math.min(16, Math.ceil((last + 1) / nv)); }
          cart[key] = nv; save(); } }, ...Array.from({ length: max }, (_, n) => h('option', { value: String(n + 1) }, String(n + 1)))); s.value = String(cart[key]); return s; };
      const preset = h('select', { onchange: () => { snap('preset'); CartView.applyPreset(cart, preset.value); save(); this.render(); } },
        ...Object.entries(CartView.PRESETS).map(([k, p]) => h('option', { value: k }, p.name)), h('option', { value: 'custom' }, 'Custom'));
      preset.value = fb.preset;
      grid.append(fld('Cart name', name, 2), fld('Columns', size('cols')), fld('Rows', size('rows')));
      grid.append(fld('Feedback', preset, 2), fld('', [
        h('button', { class: 'btn', onclick: () => app.popOutCart(cart.id) }, Icon.label('popout', 'Pop out')),
        app.show.carts.length > 1 ? h('button', { class: 'btn', onclick: () => app.deleteCart(cart.id) }, 'Delete cart') : null,
      ].filter(Boolean), 2));
      const states = [['playing', 'Playing'], ['standby', 'Standby / preview'], ['paused', 'Paused'], ['holding', 'Holding'], ['idle', 'Idle square'], ['empty', 'Empty square']];
      for (const [k, label] of states) {
        const i = h('input', { type: 'color', value: fb[k] });
        i.addEventListener('input', () => { snap('fb' + k); fb[k] = i.value; fb.preset = 'custom'; preset.value = 'custom'; app.markDirty(); app.refreshCarts(); });
        grid.append(fld(label, i));
      }
      return h('div', { class: 'ins-main' }, grid);
    }

    // Swatches for the cue colours plus a full colour picker; '' = use the cue's colour.
    colorPicker(value, onPick) {
      const wrap = h('div', { class: 'cpick' });
      const named = Object.keys(M.COLORS).filter(Boolean);
      const sw = (c, css, title) => {
        const b = h('button', { class: 'sw' + (value === c ? ' on' : ''), style: `background:${css}`, title });
        b.addEventListener('click', () => { onPick(c); this.render(); });
        return b;
      };
      wrap.append(sw('', 'repeating-linear-gradient(45deg,#333 0 4px,#222 4px 8px)', 'Use the cue colour'));
      for (const c of named) wrap.append(sw(c, `var(--c-${c})`, M.COLORS[c]));
      const isHex = value && value.startsWith('#');
      const pick = h('input', { type: 'color', value: isHex ? value : '#3d8bfd', title: 'Custom colour' });
      pick.addEventListener('input', () => onPick(pick.value));
      pick.addEventListener('change', () => this.render());
      wrap.append(pick);
      return wrap;
    }

    // ---------- VST3 inserts ----------
    vstPanel(sel, all) {
      const app = this.app;
      if (sel.length !== 1 || !('vst' in sel[0])) return h('div', { class: 'ins-hint' }, 'Select a single audio or video cue to edit its VST3 insert chain.');
      return app.vst.panel(sel[0], () => this.render());
    }

    captureHotkey(e) {
      if (!this.listening) return;
      if (['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) return;
      e.preventDefault(); e.stopPropagation();
      const { cues } = this.listening;
      this.listening = null;
      if (e.key !== 'Escape') this.app.editMany(cues, { hotkey: App.keyName(e) });
      this.render();
    }

    tickLive() { for (const fn of this.live) fn(); }
  }

  window.Inspector = Inspector;
})();
