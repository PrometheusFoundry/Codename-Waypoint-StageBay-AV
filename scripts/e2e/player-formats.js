// Every kind of video, sound and picture file in the Media Server: made with FFmpeg, added as an operator adds it, converted when the
// player decides so, then fired. It passes when the output window shows moving pictures (and sound where there is some).
//   cargo build -p cablepath-showplayer --examples && node scripts/e2e/player-formats.js [part of a name]
// Faster: three at the same time, with PART=1/3 PORT=4731, PART=2/3 PORT=4732 and PART=3/3 PORT=4733.
// Synthetic media only. Needs playwright and ffmpeg.
'use strict';
const { chromium } = require('playwright');
const { spawn, execFileSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path');
const root = path.join(__dirname, '..', '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'formats-')), port = Number(process.env.PORT || 4722);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const wait = async (what, fn, ms = 6000) => { for (const end = Date.now() + ms; Date.now() < end;) { if (await fn()) return; await sleep(80); } throw new Error(`never happened: ${what}`); };

const pic = (s = '320x180', r = 25, more = '') => ['-f', 'lavfi', '-i', `testsrc2=s=${s}:r=${r}:d=2${more}`];
const tone = (more = '') => ['-f', 'lavfi', '-i', `sine=440:d=2:r=48000${more}`];
const premul = ['-f', 'lavfi', '-i', 'color=0x800000@0.5:s=320x180:r=25:d=2,format=rgba'];
const green = (size, matrix) => ['-f', 'lavfi', '-i', `color=0x00C800:s=${size}:r=25:d=2,format=gbrp,scale=out_color_matrix=${matrix}:out_range=tv,format=yuv422p10le`];
const clear = ['-f', 'lavfi', '-i', 'color=red@0.5:s=320x180:r=25:d=2,format=rgba'];
const pcm = ['-c:a', 'pcm_s16le'], aac = ['-c:a', 'aac'], h264 = ['-c:v', 'libx264', '-preset', 'veryfast', '-pix_fmt', 'yuv420p'];
const hdr = (t) => ['-color_primaries', 'bt2020', '-color_trc', t, '-colorspace', 'bt2020nc'];
const prores = (n) => ['-c:v', 'prores_ks', '-profile:v', n, ...(n.startsWith('4444') ? ['-pix_fmt', 'yuv444p10le'] : [])];
const dv = (s, pix) => [...pic(s[0], s[1]), ...tone(), '-c:v', 'dvvideo', '-pix_fmt', pix, '-ac', '2', ...pcm];
const NTSC = ['720x480', '30000/1001'], PAL = ['720x576', 25];
const snd = (...a) => [...tone(), ...a], chans = (n) => ['-af', `pan=${n}c|${[...Array(n).keys()].map((i) => `c${i}=c0`).join('|')}`];
// name, file, FFmpeg arguments, what to look for: size, silent, alpha (what to choose), red or colour (seen at the output, over black)
const CASES = [
  ['H.264 AAC mp4', 'a.mp4', [...pic(), ...tone(), ...h264, ...aac]],
  ['H.264 m4v', 'a.m4v', [...pic(), ...tone(), ...h264, ...aac, '-f', 'mp4']],
  ['H.264 PCM mov', 'a.mov', [...pic(), ...tone(), ...h264, ...pcm]],
  ['H.264 AC-3 mkv', 'a.mkv', [...pic(), ...tone(), ...h264, '-c:a', 'ac3']],
  ['H.264 DTS mkv', 'dts.mkv', [...pic(), ...tone(), ...h264, '-ac', '2', '-c:a', 'dca', '-strict', '-2']],
  ['H.264 mp3 avi with B-frames', 'b.avi', [...pic(), ...tone(), ...h264, '-bf', '2', '-c:a', 'mp3']],
  ['H.264 ts', 'a.ts', [...pic(), ...tone(), ...h264, ...aac]],
  ['H.264 AC-3 mts (AVCHD, interlaced)', 'a.mts', [...pic('1440x1080'), ...tone(), ...h264, '-flags', '+ilme+ildct', '-x264opts', 'tff=1', '-vf', 'setfield=tff,setsar=4/3', '-c:a', 'ac3', '-f', 'mpegts'], { size: '1920x1080' }],
  ['H.264 flv', 'a.flv', [...pic(), ...tone('') , ...h264, '-ar', '44100', ...aac]],
  ['H.264 raw stream', 'a.h264', [...pic(), ...h264], { silent: true }],
  ['H.264 10-bit 4:2:2 mov', 'c.mov', [...pic(), ...tone(), '-c:v', 'libx264', '-pix_fmt', 'yuv422p10le', ...pcm]],
  ['H.264 4:4:4 mp4', 'c.mp4', [...pic(), ...tone(), '-c:v', 'libx264', '-pix_fmt', 'yuv444p', ...aac]],
  ['HEVC mp4', 'h.mp4', [...pic(), ...tone(), '-c:v', 'libx265', '-x265-params', 'log-level=none', '-pix_fmt', 'yuv420p', '-tag:v', 'hvc1', ...aac]],
  ['HEVC 10-bit hev1 mkv', 'h.mkv', [...pic(), ...tone(), '-c:v', 'libx265', '-x265-params', 'log-level=none', '-pix_fmt', 'yuv420p10le', ...aac]],
  ['HEVC HDR10 mov', 'hdr.mov', [...pic(), ...tone(), '-c:v', 'libx265', '-x265-params', 'log-level=none', '-pix_fmt', 'yuv420p10le', ...hdr('smpte2084'), ...aac]],
  ['HEVC HLG mp4 (phone)', 'hlg.mp4', [...pic(), ...tone(), '-c:v', 'libx265', '-x265-params', 'log-level=none', '-pix_fmt', 'yuv420p10le', ...hdr('arib-std-b67'), ...aac]],
  ['HDR that only the container names', 'hdr2.mp4', ['UNTAGGED']],
  ['HEVC raw stream', 'a.hevc', [...pic(), '-c:v', 'libx265', '-x265-params', 'log-level=none'], { silent: true }],
  ['VP8 webm', 'v8.webm', [...pic(), ...tone(), '-c:v', 'libvpx', '-c:a', 'libvorbis']],
  ['VP9 webm', 'v9.webm', [...pic(), ...tone(), '-c:v', 'libvpx-vp9', '-c:a', 'libopus']],
  ['VP9 10-bit webm', 'v10.webm', [...pic(), ...tone(), '-c:v', 'libvpx-vp9', '-pix_fmt', 'yuv420p10le', '-c:a', 'libopus']],
  ['VP9 mp4', 'v9.mp4', [...pic(), ...tone(), '-c:v', 'libvpx-vp9', ...aac]],
  ['AV1 mp4', 'av1.mp4', [...pic(), ...tone(), '-c:v', 'libsvtav1', '-preset', '12', ...aac]],
  ['AV1 10-bit webm', 'av1.webm', [...pic(), ...tone(), '-c:v', 'libsvtav1', '-preset', '12', '-pix_fmt', 'yuv420p10le', '-c:a', 'libopus']],
  ['AV1 in ivf', 'av1.ivf', [...pic(), '-c:v', 'libsvtav1', '-preset', '12'], { silent: true }],
  ['ProRes 422 HQ mov', 'p.mov', [...pic(), ...tone(), '-c:v', 'prores_ks', '-profile:v', '3', ...pcm]],
  ['ProRes 4444 with transparency', 'p4.mov', [...clear, ...tone(), '-c:v', 'prores_ks', '-profile:v', '4444', '-pix_fmt', 'yuva444p10le', ...pcm]],
  ['ProRes mxf', 'p.mxf', [...pic(), ...tone(), '-c:v', 'prores_ks', ...pcm]],
  ['DNxHD mov', 'd.mov', [...pic('1920x1080'), ...tone(), '-c:v', 'dnxhd', '-b:v', '120M', '-pix_fmt', 'yuv422p', ...pcm]],
  ['DNxHR HQ mxf', 'd.mxf', [...pic('1280x720'), ...tone(), '-c:v', 'dnxhd', '-profile:v', 'dnxhr_hq', '-pix_fmt', 'yuv422p', ...pcm]],
  ['XDCAM MPEG-2 4:2:2 mxf, 8 mono tracks', 'x.mxf', [...pic('1920x1080'), ...tone(), '-map', '0:v', ...Array(8).fill(['-map', '1:a']).flat(), '-c:v', 'mpeg2video', '-pix_fmt', 'yuv422p', '-b:v', '50M', '-flags', '+ilme+ildct', '-top', '1', ...pcm]],
  ['HAP mov', 'hap.mov', [...pic(), ...tone(), '-c:v', 'hap', ...pcm]],
  ['HAP Alpha mov', 'hapa.mov', [...clear, ...tone(), '-c:v', 'hap', '-format', 'hap_alpha', ...pcm]],
  ['HAP Q mov', 'hapq.mov', [...pic(), ...tone(), '-c:v', 'hap', '-format', 'hap_q', ...pcm]],
  ['CineForm mov', 'cf.mov', [...pic(), ...tone(), '-c:v', 'cfhd', '-pix_fmt', 'yuv422p10le', ...pcm]],
  ['Animation (RLE) with transparency', 'rle.mov', [...clear, ...tone(), '-c:v', 'qtrle', ...pcm]],
  ['PNG frames in mov', 'png.mov', [...pic(), ...tone(), '-c:v', 'png', ...pcm]],
  ['uncompressed v210 mov', 'v210.mov', [...pic(), ...tone(), '-c:v', 'v210', ...pcm]],
  ['uncompressed RGB avi', 'raw.avi', [...pic(), ...tone(), '-c:v', 'rawvideo', '-pix_fmt', 'bgr24', ...pcm]],
  ['Motion JPEG avi', 'mj.avi', [...pic(), ...tone(), '-c:v', 'mjpeg', ...pcm]],
  ['JPEG 2000 mxf', 'j2k.mxf', [...pic(), ...tone(), '-c:v', 'jpeg2000', ...pcm]],
  ['FFV1 FLAC mkv', 'ffv1.mkv', [...pic(), ...tone(), '-c:v', 'ffv1', '-c:a', 'flac']],
  ['HuffYUV avi', 'huff.avi', [...pic(), ...tone(), '-c:v', 'huffyuv', '-pix_fmt', 'yuv422p', ...pcm]],
  ['Ut Video avi', 'ut.avi', [...pic(), ...tone(), '-c:v', 'utvideo', ...pcm]],
  ['MPEG-4 (DivX, Xvid) avi', 'xvid.avi', [...pic(), ...tone(), '-c:v', 'mpeg4', '-vtag', 'XVID', '-c:a', 'mp3']],
  ['MPEG-4 .divx', 'a.divx', [...pic(), ...tone(), '-c:v', 'mpeg4', '-c:a', 'mp3', '-f', 'avi']],
  ['MS MPEG-4 v3 avi', 'ms.avi', [...pic(), ...tone(), '-c:v', 'msmpeg4', '-c:a', 'mp3']],
  ['MPEG-1 mpg', 'one.mpg', [...pic(), ...tone(), '-c:v', 'mpeg1video', '-c:a', 'mp2']],
  ['MPEG-2 AC-3 vob (DVD, 4:3)', 'a.vob', [...pic('720x576'), ...tone(), '-c:v', 'mpeg2video', '-aspect', '4:3', '-c:a', 'ac3', '-f', 'vob'], { size: '768x576' }],
  ['MPEG-2 m2v', 'a.m2v', [...pic(), '-c:v', 'mpeg2video'], { silent: true }],
  ['MPEG-2 m2ts', 'a.m2ts', [...pic(), ...tone(), '-c:v', 'mpeg2video', '-c:a', 'ac3', '-f', 'mpegts']],
  ['HDV .m2t', 'a.m2t', [...pic('1440x1080'), ...tone(), '-c:v', 'mpeg2video', '-aspect', '16:9', '-c:a', 'mp2', '-f', 'mpegts'], { size: '1920x1080' }],
  ['DV avi (PAL)', 'dv.avi', [...pic('720x576'), ...tone(), '-c:v', 'dvvideo', '-pix_fmt', 'yuv420p', '-ac', '2', ...pcm]],
  ['raw DV .dv', 'a.dv', [...pic('720x576'), ...tone(), '-c:v', 'dvvideo', '-pix_fmt', 'yuv420p', '-ac', '2', ...pcm]],
  ['WMV WMA', 'a.wmv', [...pic(), ...tone(), '-c:v', 'wmv2', '-c:a', 'wmav2']],
  ['WMV in .asf', 'a.asf', [...pic(), ...tone(), '-c:v', 'wmv2', '-c:a', 'wmav2']],
  ['Flash flv', 'old.flv', [...pic(), ...tone(), '-c:v', 'flv', '-ar', '44100', '-c:a', 'mp3']],
  ['Flash .f4v', 'a.f4v', [...pic(), ...tone(), ...h264, ...aac, '-f', 'mp4']],
  ['3GP H.263', 'a.3gp', [...pic('352x288'), ...tone(), '-c:v', 'h263', ...aac]],
  ['3G2', 'a.3g2', [...pic(), ...tone(), ...h264, ...aac]],
  ['Theora ogv', 'a.ogv', [...pic(), ...tone(), '-c:v', 'libtheora', '-c:a', 'libvorbis']],
  ['RealVideo rm', 'a.rm', [...pic('352x288'), ...tone(), '-c:v', 'rv20', '-c:a', 'ac3']],
  ['Cinepak mov', 'cine.mov', [...pic(), ...tone(), '-c:v', 'cinepak', ...pcm]],
  ['Sorenson mov', 'svq.mov', [...pic(), ...tone(), '-c:v', 'svq1', '-pix_fmt', 'yuv410p', ...pcm]],
  ['Y4M', 'a.y4m', [...pic()], { silent: true }],
  ['NUT', 'a.nut', [...pic(), ...tone(), '-c:v', 'ffv1', ...pcm]],
  ['GXF', 'a.gxf', [...pic('720x576'), ...tone(), '-c:v', 'mpeg2video', '-r', '25', ...pcm]],
  ['VP9 with transparency webm', 'va.webm', [...clear, ...tone(), '-c:v', 'libvpx-vp9', '-pix_fmt', 'yuva420p', '-c:a', 'libopus']],
  ['odd size 641x361', 'odd.avi', [...pic('641x361'), ...tone(), '-c:v', 'rawvideo', '-pix_fmt', 'bgr24', ...pcm]],
  ['LED strip 3840x216 ProRes', 'led.mov', [...pic('3840x216'), '-c:v', 'prores_ks'], { silent: true, size: '3840x216' }],
  ['wide LED 5760x1080 ProRes', 'wide.mov', [...pic('5760x1080', 10), '-c:v', 'prores_ks'], { silent: true, size: '5760x1080' }],
  ['portrait phone film (turned)', 'turn.mp4', ['TURN'], { size: '180x320' }],
  ['120 frames a second', 'fast.mov', [...pic('320x180', 120), ...tone(), '-c:v', 'prores_ks', ...pcm]],
  ['16 sound channels', 'ch16.mov', [...pic(), ...tone(), '-c:v', 'prores_ks', '-af', `pan=16c|${[...Array(16).keys()].map((i) => `c${i}=c0`).join('|')}`, ...pcm]],
  ['5.1 PCM sound', 'ch6.mov', [...pic(), ...tone(), '-c:v', 'prores_ks', '-af', 'pan=5.1|c0=c0|c1=c0|c2=c0|c3=c0|c4=c0|c5=c0', '-c:a', 'pcm_s24le']],
  ['192 kHz sound', 'hi.mov', [...pic(), ...tone(), '-c:v', 'prores_ks', '-ar', '192000', '-c:a', 'pcm_s24le']],
  // The list of codecs that QLab 5 plays, where a line above does not have it already.
  ['ProRes 422 Proxy mov', 'q0.mov', [...pic(), ...tone(), ...prores('proxy'), ...pcm]],
  ['ProRes 422 LT mov', 'q1.mov', [...pic(), ...tone(), ...prores('lt'), ...pcm]],
  ['ProRes 422 mov', 'q2.mov', [...pic(), ...tone(), ...prores('standard'), ...pcm]],
  ['ProRes 4444 mov, no transparency', 'q4.mov', [...pic(), ...tone(), ...prores('4444'), ...pcm]],
  ['ProRes 4444 XQ mov', 'q5.mov', [...pic(), ...tone(), ...prores('4444xq'), ...pcm]],
  ['Photo-JPEG mov', 'q6.mov', [...pic(), ...tone(), '-c:v', 'mjpeg', '-pix_fmt', 'yuvj422p', ...pcm]],
  ['MPEG-1 mov', 'q7.mov', [...pic(), ...tone(), '-c:v', 'mpeg1video', ...pcm]],
  ['MPEG-2 mov', 'q8.mov', [...pic(), ...tone(), '-c:v', 'mpeg2video', ...pcm]],
  ['MPEG-4 mp4', 'q9.mp4', [...pic(), ...tone(), '-c:v', 'mpeg4', ...aac]],
  ['H.263 mov', 'q10.mov', [...pic('352x288'), ...tone(), '-c:v', 'h263', ...pcm]],
  ['HEVC mov', 'q11.mov', [...pic(), ...tone(), '-c:v', 'libx265', '-x265-params', 'log-level=none', '-pix_fmt', 'yuv420p', '-tag:v', 'hvc1', ...aac]],
  ['DV NTSC mov', 'q12.mov', dv(NTSC, 'yuv411p')], ['DV PAL mov', 'q13.mov', dv(PAL, 'yuv420p')],
  ['DVCPRO PAL mov', 'q14.mov', dv(PAL, 'yuv411p')],
  ['DVCPRO50 NTSC mov', 'q15.mov', dv(NTSC, 'yuv422p')], ['DVCPRO50 PAL mov', 'q16.mov', dv(PAL, 'yuv422p')],
  ['small ProRes tagged bt709, colour', 'c1.mov', [...green('320x180', 'bt709'), ...tone(), ...prores('hq'), '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', ...pcm], { colour: [0, 200, 0] }],
  ['small ProRes without tags, colour', 'c2.mov', [...green('320x180', 'bt601'), ...tone(), ...prores('hq'), ...pcm], { colour: [0, 200, 0] }],
  ['wide LED strip ProRes without tags, colour', 'c3.mov', [...green('1920x180', 'bt709'), ...tone(), ...prores('hq'), ...pcm], { size: '1920x180', colour: [0, 200, 0] }],
  ['transparent ProRes 4444, premultiplied, kept', 'k1.mov', [...premul, ...tone(), '-c:v', 'prores_ks', '-profile:v', '4444', '-pix_fmt', 'yuva444p10le', ...pcm], { alpha: 'keep', red: 128 }],
  ['transparent ProRes 4444, straight, kept', 'k2.mov', [...clear, ...tone(), '-c:v', 'prores_ks', '-profile:v', '4444', '-pix_fmt', 'yuva444p10le', ...pcm], { alpha: 'keep', red: 128 }],
  ['transparent HAP Alpha, premultiplied, kept', 'k3.mov', [...premul, ...tone(), '-c:v', 'hap', '-format', 'hap_alpha', ...pcm], { alpha: 'keep', red: 128 }],
  ['transparent ProRes 4444, premultiplied, flattened', 'k4.mov', [...premul, ...tone(), '-c:v', 'prores_ks', '-profile:v', '4444', '-pix_fmt', 'yuva444p10le', ...pcm], { alpha: 'flatten', red: 128 }],
  ['transparent ProRes 4444, straight, flattened', 'k5.mov', [...clear, ...tone(), '-c:v', 'prores_ks', '-profile:v', '4444', '-pix_fmt', 'yuva444p10le', ...pcm], { alpha: 'flatten', red: 128 }],
  ['transparent PNG frames mov, straight, kept', 'k6.mov', [...clear, ...tone(), '-c:v', 'png', ...pcm], { alpha: 'keep', red: 128 }],
  ['second sound track of an mp4', 'two.mp4', [...pic(), '-f', 'lavfi', '-i', 'anullsrc=r=48000:cl=stereo:d=2', ...tone(), '-map', '0:v', '-map', '1:a', '-map', '2:a', ...h264, ...aac], { track: 1 }],

  // Sound files.
  ...[['8-bit', 'pcm_u8'], ['16-bit', 'pcm_s16le'], ['24-bit', 'pcm_s24le'], ['32-bit', 'pcm_s32le'], ['float', 'pcm_f32le'], ['64-bit float', 'pcm_f64le'], ['ADPCM', 'adpcm_ima_wav'], ['mu-law', 'pcm_mulaw']]
    .map(([n, c]) => [`sound WAV ${n}`, `${c}.wav`, snd('-c:a', c)]),
  ...[8000, 22050, 44100, 88200, 96000, 192000].map((r) => [`sound WAV ${r} Hz`, `r${r}.wav`, snd('-ar', String(r), '-c:a', 'pcm_s24le')]),
  ...[6, 8, 16].map((n) => [`sound WAV ${n} channels`, `n${n}.wav`, snd(...chans(n), '-c:a', 'pcm_s24le')]),
  ['sound WAV RF64 (over 4 GB kind)', 'rf.wav', snd('-rf64', 'always', ...pcm)], ['sound Wave64', 'a.w64', snd(...pcm)],
  ['sound AIFF 16-bit', 'a.aiff', snd('-c:a', 'pcm_s16be')], ['sound AIF 24-bit 96 kHz', 'b.aif', snd('-ar', '96000', '-c:a', 'pcm_s24be')], ['sound AIFC float', 'c.aifc', snd('-c:a', 'pcm_f32be', '-f', 'aiff')],
  ['sound CAF PCM', 'a.caf', snd('-c:a', 'pcm_s24le')], ['sound CAF AAC', 'b.caf', snd(...aac)], ['sound CAF Apple Lossless', 'c.caf', snd('-c:a', 'alac')],
  ['sound AAC', 'a.aac', snd(...aac)], ['sound M4A AAC', 'a.m4a', snd(...aac)], ['sound M4A Apple Lossless', 'b.m4a', snd('-c:a', 'alac')], ['sound M4A 5.1', 'c.m4a', snd(...chans(6), ...aac)],
  ['sound MP4 with only sound', 'only.mp4', snd(...aac)], ['sound MOV with only sound', 'only.mov', snd(...pcm)], ['sound M4B', 'a.m4b', snd(...aac, '-f', 'ipod')],
  ['sound MP3', 'a.mp3', snd('-c:a', 'libmp3lame')], ['sound MP3 variable rate', 'v.mp3', snd('-c:a', 'libmp3lame', '-q:a', '5')], ['sound MP2', 'a.mp2', snd('-c:a', 'mp2')],
  ['sound FLAC 24-bit 96 kHz', 'a.flac', snd('-ar', '96000', '-sample_fmt', 's32', '-c:a', 'flac')], ['sound OGG Vorbis', 'a.ogg', snd('-c:a', 'libvorbis')], ['sound OGG FLAC', 'b.oga', snd('-c:a', 'flac', '-f', 'ogg')], ['sound Opus', 'a.opus', snd('-c:a', 'libopus')],
  ['sound WMA', 'a.wma', snd('-c:a', 'wmav2')], ['sound AC-3', 'a.ac3', snd('-c:a', 'ac3')], ['sound E-AC-3', 'a.eac3', snd('-c:a', 'eac3')], ['sound DTS', 'a.dts', snd('-ac', '2', '-c:a', 'dca', '-strict', '-2')],
  ['sound MKA', 'a.mka', snd('-c:a', 'flac')], ['sound WebM', 'a.weba', snd('-c:a', 'libopus', '-f', 'webm')], ['sound WavPack', 'a.wv', snd('-c:a', 'wavpack')], ['sound TTA', 'a.tta', snd('-c:a', 'tta')], ['sound AU', 'a.au', snd('-c:a', 'pcm_s16be')],

  // Still pictures.
  ...['png', 'jpg', 'gif', 'webp', 'bmp', 'avif', 'tif', 'tiff', 'tga', 'jp2', 'dpx', 'exr'].map((e) => [`picture ${e.toUpperCase()}`, `p.${e}`, [...pic(), ...(e === 'exr' ? ['-pix_fmt', 'gbrpf32le'] : []), '-frames:v', '1', '-update', '1']]),
  ['difficult file name', 'é # 100% & [v2] \'x\'.mov', [...pic(), ...tone(), '-c:v', 'prores_ks', ...pcm]],
  ['capitals .MOV', 'LOUD.MOV', [...pic(), ...tone(), '-c:v', 'prores_ks', ...pcm]],
];

(async () => {
  const only = process.argv[2], [part, parts] = (process.env.PART || '1/1').split('/').map(Number);
  const srv = spawn(path.join(root, 'target/debug/examples/serve'), [String(port), path.join(dir, 'data')], { env: { ...process.env } });
  let said = ''; srv.stdout.on('data', (d) => { said += d; });
  const browser = await chromium.launch({ args: ['--autoplay-policy=no-user-gesture-required', '--site-per-process', '--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream'] });
  const failed = []; let passed = 0;
  try {
    await wait('server', () => /ready/.test(said));
    const ctx = await browser.newContext({ viewport: { width: 1600, height: 950 }, permissions: ['midi', 'midi-sysex', 'microphone'] });
    const page = await ctx.newPage(); page.setDefaultTimeout(5000);
    await page.goto(`http://stagebay.localhost:${port}/__test/stagebay`);
    const frame = (re) => page.frames().find((f) => re.test(f.url()));
    await wait('the pages', () => frame(/index\.html/) && frame(/playback\.html/));
    const ui = frame(/index\.html/), pb = frame(/playback\.html/);
    await ui.getByText('New session').click();
    await wait('FFmpeg', () => ui.evaluate(() => app.media.available));
    console.log(await ui.evaluate(() => `HEVC played directly here: ${app.media.hevc}`));
    let k = 0;
    for (const [n, [name, file, args, want = {}]] of CASES.entries()) {
      if (n % parts !== part - 1) continue;
      if (only && !name.toLowerCase().includes(only.toLowerCase())) continue;
      const at = path.join(dir, String(++k)); fs.mkdirSync(at); const f = path.join(at, file);
      try {
        if (args[0] === 'TURN') {
          const flat = path.join(at, 'flat.mp4');
          execFileSync('ffmpeg', ['-v', 'error', '-y', ...pic(), ...tone(), ...h264, ...aac, flat]);
          execFileSync('ffmpeg', ['-v', 'error', '-y', '-display_rotation', '90', '-i', flat, '-c', 'copy', f]); fs.unlinkSync(flat);
        } else if (args[0] === 'UNTAGGED') { // the film itself does not say HDR10, the container does
          const flat = path.join(at, 'flat.mp4');
          execFileSync('ffmpeg', ['-v', 'error', '-y', ...pic(), ...tone(), ...h264, ...aac, flat]);
          execFileSync('ffmpeg', ['-v', 'error', '-y', '-i', flat, '-c', 'copy', ...hdr('smpte2084'), f]); fs.unlinkSync(flat);
        } else execFileSync('ffmpeg', ['-v', 'error', '-y', ...args, f], { stdio: ['ignore', 'ignore', 'pipe'] });
      } catch (e) { console.log(`skip  ${name}: this FFmpeg cannot make it (${String(e.stderr || e.message).trim().split('\n').pop().slice(0, 120)})`); continue; }
      const before = fs.statSync(f).mtimeMs + '/' + fs.statSync(f).size;
      try {
        await ui.evaluate(() => { app.closeModal(); app.pb('hardStop'); app.show.cues.splice(0); app.selection.clear(); app.afterStructure(); document.getElementById('toasts').innerHTML = ''; });
        await wait('silence', () => pb.evaluate(() => !playback.engine.runs.size && !playback.show.cues.length));
        const id = await ui.evaluate(async (f) => { const c = await app.addFiles([f]); return c[0] && c[0].id; }, f);
        if (!id) throw new Error('not accepted as a media file');
        const type = (/^(sound|picture) /.exec(name) || [])[1] || 'video';
        if (type !== 'picture' || /tif|tga|jp2|dpx|exr/i.test(file)) await wait('the check', () => ui.evaluate((f) => app.media.info.has(f), f), 15000);
        const kind = await ui.evaluate((id) => app.find(id).type, id);
        if (kind !== { sound: 'audio', picture: 'image', video: 'video' }[type]) throw new Error(`taken as ${kind}`);
        await sleep(150);
        await wait('the end of the conversion', () => ui.evaluate(() => !app.media.busy && !app.media.queue.length), 60000);
        const settled = () => wait('the end of the conversion', () => ui.evaluate(() => !app.media.busy && !app.media.queue.length), 60000);
        if (want.alpha === 'keep') { await ui.evaluate((id) => { const c = app.find(id); app.media.setAlpha(c, 'keep'); app.media.enqueue(c, false); }, id); await sleep(100); await settled(); }
        if (want.track) {
          await ui.evaluate(() => app.media.open()); // chosen in the window, as an operator does
          await ui.locator('.mt-row select').last().selectOption(String(want.track)); await sleep(400); await settled(); await ui.evaluate(() => app.closeModal());
        }
        const done = await ui.evaluate((id) => { const c = app.find(id), i = app.media.info.get(c.file); return { file: c.file, how: c.type === 'image' ? { video: 'PNG' } : app.media.describe(i), as: c.type === 'image' ? [] : app.media.assess(c, i).reasons }; }, id);
        if (done.as.length) throw new Error(`still not playable: ${done.as.join(', ')}`);
        await sleep(100);
        await ui.evaluate((id) => app.pb('fireOrResume', { id }), id);
        const out = () => ctx.pages().find((p) => p !== page && !p.isClosed());
        const seen = () => out() && out().evaluate(() => { const v = [...document.querySelectorAll('video')].find((v) => v.currentTime > 0); return v && { t: v.currentTime, size: `${v.videoWidth}x${v.videoHeight}`, frames: v.getVideoPlaybackQuality().totalVideoFrames, sound: v.webkitAudioDecodedByteCount }; }).catch(() => null);
        // What the engine hears before the loudness control of the cue.
        const loud = () => pb.evaluate((id) => { const r = playback.engine.runs.get(id); if (!r || !r.g) return 0; const b = new Float32Array(1024); r.g.analyser.getFloatTimeDomainData(b); return Math.max(...b); }, id);
        const heard = () => wait('sound', async () => (await loud()) > 0.02, 4000);
        const result = (size) => { passed++; console.log(`ok    ${name}: ${done.file === f ? 'plays as it is' : `converted to ${done.how.video || done.file.split('.').pop().toUpperCase()}`}${size ? ` [${size}]` : ''}`); };
        if (type === 'sound') {
          await heard();
          const d = await ui.evaluate((id) => app.find(id).duration, id);
          if (Math.abs(d - 2) > 0.15) throw new Error(`lasts ${d} s, not 2`);
          result(); continue;
        }
        if (type === 'picture') {
          let size; await wait('the picture', async () => { size = out() && await out().evaluate(() => { const i = document.querySelector('img'); return i && i.naturalWidth && `${i.naturalWidth}x${i.naturalHeight}`; }).catch(() => 0); return size; });
          if (size !== '320x180') throw new Error(`size ${size}`);
          result(size); continue;
        }
        let s; await wait('moving pictures', async () => { s = await seen(); return s && s.frames > 5 && s.t > 0.2 && s.size !== '0x0'; }, 8000);
        if (want.size && s.size !== want.size) throw new Error(`size ${s.size}, not ${want.size}`);
        if (!want.silent) await heard();
        const colour = want.colour || (want.red && [want.red, 0, 0]);
        if (colour) {
          const shot = path.join(at, 'shot.png'); await out().screenshot({ path: shot });
          const got = [...execFileSync('ffmpeg', ['-v', 'error', '-i', shot, '-vf', 'crop=8:8,scale=1:1,format=rgb24', '-f', 'rawvideo', '-'])];
          if (got.some((c, i) => Math.abs(c - colour[i]) > 12)) throw new Error(`colour ${got}, not ${colour}`);
        }
        const after = fs.statSync(f).mtimeMs + '/' + fs.statSync(f).size;
        if (after !== before) throw new Error('THE ORIGINAL CHANGED');
        result(s.size);
      } catch (e) {
        failed.push(name);
        console.log(`FAIL  ${name}: ${e.message.split('\n')[0]} [${(await ui.evaluate(() => document.getElementById('toasts').innerText).catch(() => '')).replace(/\n/g, ' ').slice(-300)}]`);
      }
    }
  } finally {
    await browser.close(); srv.kill(); fs.rmSync(dir, { recursive: true, force: true });
  }
  console.log(`${passed} play, ${failed.length} do not${failed.length ? `: ${failed.join('; ')}` : ''}`);
  process.exit(failed.length ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
