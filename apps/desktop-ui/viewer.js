// StageBay plan viewer: draws the whole drawing (cablepath-view binary list)
// on a <canvas> under the SVG overlay. Display only; no length comes from here.
// Offline, no dependencies. Format: crates/view/src/format.rs ("SBV1").
(function () {
  "use strict";
  var V = null;

  function load(buffer) {
    var dv = new DataView(buffer);
    var u8 = new Uint8Array(buffer);
    var p = 0;
    var dec = new TextDecoder("utf-8");
    function u32() { var v = dv.getUint32(p, true); p += 4; return v; }
    function f32() { var v = dv.getFloat32(p, true); p += 4; return v; }
    function f64() { var v = dv.getFloat64(p, true); p += 8; return v; }
    function str() { var n = u32(); var s = dec.decode(u8.subarray(p, p + n)); p += n; return s; }
    function bad(m) { throw new Error("invalid drawing view: " + m); }
    if (u8.length < 4 || String.fromCharCode(u8[0], u8[1], u8[2], u8[3]) !== "SBV1") bad("magic");
    p = 4;
    var origin = [f64(), f64()];
    var extents = [f64(), f64(), f64(), f64()];
    var core = [f64(), f64(), f64(), f64()];
    var truncated = u8[p++] !== 0;
    var layers = [];
    var n = u32();
    var i, j;
    for (i = 0; i < n; i++) {
      var name = str();
      var rgb = [u8[p], u8[p + 1], u8[p + 2]]; p += 3;
      var off = u8[p++] !== 0;
      layers.push({ name: name, rgb: rgb, off: off, strokes: u32() });
    }
    var groups = [];
    n = u32();
    for (i = 0; i < n; i++) {
      var layer = u32();
      if (layer >= layers.length) bad("layer");
      var grgb = [u8[p], u8[p + 1], u8[p + 2]]; p += 3;
      var nr = u32();
      // start,len per run, then 4 f32 box per run (typed arrays for speed).
      var start = new Uint32Array(nr), len = new Uint32Array(nr), box = new Float32Array(nr * 4);
      for (j = 0; j < nr; j++) {
        start[j] = u32(); len[j] = u32();
        box[j * 4] = f32(); box[j * 4 + 1] = f32(); box[j * 4 + 2] = f32(); box[j * 4 + 3] = f32();
      }
      var np = u32();
      if (p + np * 8 > u8.length) bad("points");
      var coords = new Float32Array(buffer.slice(p, p + np * 8));
      p += np * 8;
      for (j = 0; j < nr; j++) if (start[j] + len[j] > np) bad("stroke");
      groups.push({ layer: layer, rgb: visible(grgb), start: start, len: len, box: box, coords: coords, cur: 0 });
    }
    var texts = [];
    n = u32();
    for (i = 0; i < n; i++) {
      var tl = u32();
      var trgb = [u8[p], u8[p + 1], u8[p + 2]]; p += 3;
      var x = f32(), y = f32(), h = f32(), r = f32();
      texts.push({ layer: tl, rgb: visible(trgb), x: x, y: y, h: h, r: r, s: str() });
    }
    var skipped = [];
    n = u32();
    for (i = 0; i < n; i++) skipped.push([str(), u32()]);
    V = { origin: origin, extents: extents, core: core, layers: layers, groups: groups, texts: texts };
    var total = 0;
    for (i = 0; i < groups.length; i++) total += groups[i].start.length;
    return {
      origin: origin, extents: extents, core: core, truncated: truncated, skipped: skipped, strokes: total,
      layers: layers.map(function (l) {
        return { name: l.name, color: css(l.rgb), off: l.off, strokes: l.strokes };
      }),
    };
  }

  // Near-black strokes vanish on the dark canvas: lift them.
  function visible(c) {
    return (c[0] + c[1] + c[2] < 90) ? [200, 200, 200] : c;
  }
  function css(c) { return "rgb(" + c[0] + "," + c[1] + "," + c[2] + ")"; }

  function unload() { V = null; }

  // viewBox [x, y, w, h] in SVG user units (user y = -drawing y), as the SVG
  // draws it with preserveAspectRatio "xMidYMid meet". `hidden`: layer names.
  // `budgetMs`: stop early (biggest strokes are drawn first) and report
  // `complete: false`; a later call with a larger budget finishes the picture.
  function draw(canvas, vbx, vby, vbw, vbh, hidden, budgetMs) {
    if (!V) return { complete: true, drawn: 0 };
    var dpr = window.devicePixelRatio || 1;
    var W = canvas.clientWidth, H = canvas.clientHeight;
    if (!W || !H) return { complete: true, drawn: 0 };
    var pw = Math.round(W * dpr), ph = Math.round(H * dpr);
    if (canvas.width !== pw || canvas.height !== ph) { canvas.width = pw; canvas.height = ph; }
    var ctx = canvas.getContext("2d");
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, pw, ph);
    var s = Math.min(pw / vbw, ph / vbh); // device px per drawing unit
    var ox = (pw - vbw * s) / 2 - vbx * s;
    var oy = (ph - vbh * s) / 2 - vby * s;
    var o0 = V.origin[0], o1 = V.origin[1];
    // Visible window in stored (origin-relative) coordinates.
    var wx0 = (0 - ox) / s - o0, wx1 = (pw - ox) / s - o0;
    var wy1 = -((0 - oy) / s) - o1, wy0 = -((ph - oy) / s) - o1;
    var hide = {};
    for (var h = 0; h < hidden.length; h++) hide[hidden[h]] = true;
    var layerHidden = V.layers.map(function (l) { return !!hide[l.name]; });
    var t0 = performance.now();
    ctx.lineWidth = Math.max(1, dpr);
    ctx.lineJoin = "round";
    ctx.lineCap = "round";
    var groups = V.groups, g, k;
    for (k = 0; k < groups.length; k++) groups[k].cur = 0;
    // Tiers by on-screen size: big strokes of every layer first.
    var tiers = [60, 12, 3, 0.6];
    var drawn = 0, complete = true, stop = false;
    for (var ti = 0; ti < tiers.length && !stop; ti++) {
      var minLocal = tiers[ti] / s;
      for (k = 0; k < groups.length && !stop; k++) {
        g = groups[k];
        if (layerHidden[g.layer]) continue;
        var box = g.box, start = g.start, len = g.len, c = g.coords;
        var n = start.length, i = g.cur;
        ctx.strokeStyle = css(g.rgb);
        ctx.beginPath();
        var any = false;
        for (; i < n; i++) {
          var b = i * 4;
          var bw = box[b + 2] - box[b], bh = box[b + 3] - box[b + 1];
          if ((bw > bh ? bw : bh) < minLocal) break; // sorted large to small
          if (box[b + 2] < wx0 || box[b] > wx1 || box[b + 3] < wy0 || box[b + 1] > wy1) continue;
          var a = start[i] * 2, e = a + len[i] * 2;
          ctx.moveTo((c[a] + o0) * s + ox, -(c[a + 1] + o1) * s + oy);
          for (a += 2; a < e; a += 2) ctx.lineTo((c[a] + o0) * s + ox, -(c[a + 1] + o1) * s + oy);
          any = true;
          drawn++;
          if ((drawn & 511) === 0 && performance.now() - t0 > budgetMs) {
            stop = true; complete = false; i++; break;
          }
        }
        g.cur = i;
        if (any) ctx.stroke();
      }
    }
    // Text, only where it is readable.
    if (!stop) {
      var texts = V.texts, nt = 0;
      ctx.textBaseline = "alphabetic";
      for (var q = 0; q < texts.length; q++) {
        var t = texts[q];
        if (layerHidden[t.layer]) continue;
        var px = t.h * s;
        if (px < 5 || px > 400) continue;
        if (t.x < wx0 - t.h * 40 || t.x > wx1 || t.y < wy0 - t.h || t.y > wy1 + t.h) continue;
        ctx.fillStyle = css(t.rgb);
        ctx.font = px.toFixed(1) + "px sans-serif";
        var X = (t.x + o0) * s + ox, Y = -(t.y + o1) * s + oy;
        if (t.r) {
          ctx.save(); ctx.translate(X, Y); ctx.rotate(-t.r); ctx.fillText(t.s, 0, 0); ctx.restore();
        } else {
          ctx.fillText(t.s, X, Y);
        }
        if ((++nt & 255) === 0 && performance.now() - t0 > budgetMs) { complete = false; break; }
      }
    }
    return { complete: complete, drawn: drawn };
  }

  window.sbView = { load: load, unload: unload, draw: draw };
})();
