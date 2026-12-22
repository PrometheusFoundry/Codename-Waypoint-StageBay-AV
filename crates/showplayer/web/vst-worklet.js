// AudioWorklet insert: streams the cue's stereo signal to the native VST3 host (through a
// MessagePort that goes straight to the main process) and plays back the processed audio.
// A small jitter buffer (prefill) absorbs IPC timing; latency = prefill + one block.
class SpVstInsert extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const o = (options && options.processorOptions) || {};
    this.block = o.block || 256;
    this.prefill = o.prefill || 2048;
    this.send = new Float32Array(this.block * 2);
    this.sendPos = 0;
    this.q = []; this.qFrames = 0; this.head = null; this.headPos = 0;
    this.primed = false; this.link = null; this.alive = true; this.underruns = 0;
    this.port.onmessage = (e) => {
      const d = e.data;
      if (d.type === 'link') {
        this.link = d.port;
        this.link.onmessage = (m) => { const buf = m.data; if (buf && buf.length) { this.q.push(buf); this.qFrames += buf.length / 2; } };
      } else if (d.type === 'close') {
        this.alive = false;
        if (this.link) this.link.close();
      }
    };
  }
  process(inputs, outputs) {
    if (!this.alive) return false;
    const inp = inputs[0] || [], out = outputs[0];
    const L = inp[0], R = inp[1] || inp[0];
    const oL = out[0], oR = out[1] || out[0];
    const n = oL.length;
    if (this.link) {
      for (let i = 0; i < n; i++) {
        this.send[this.sendPos * 2] = L ? L[i] : 0;
        this.send[this.sendPos * 2 + 1] = R ? R[i] : 0;
        if (++this.sendPos === this.block) {
          // Copied, not transferred: the port crosses into the main process, which can't take
          // ownership of an ArrayBuffer living in this audio thread.
          try { this.link.postMessage(this.send); } catch (e) { this.port.postMessage({ type: 'error', message: String(e) }); }
          this.sendPos = 0;
        }
      }
    }
    if (!this.primed && this.qFrames >= this.prefill) this.primed = true;
    if (!this.primed) { oL.fill(0); if (oR !== oL) oR.fill(0); return true; }
    for (let i = 0; i < n; i++) {
      if (!this.head || this.headPos >= this.head.length) {
        this.head = this.q.shift(); this.headPos = 0;
        if (!this.head) {
          // Starved: output silence and re-buffer, keeping latency constant.
          this.primed = false; this.underruns++;
          for (let j = i; j < n; j++) { oL[j] = 0; oR[j] = 0; }
          this.port.postMessage({ type: 'underrun', count: this.underruns });
          return true;
        }
      }
      oL[i] = this.head[this.headPos++];
      oR[i] = this.head[this.headPos++];
      this.qFrames--;
    }
    return true;
  }
}
registerProcessor('sp-vst-insert', SpVstInsert);
