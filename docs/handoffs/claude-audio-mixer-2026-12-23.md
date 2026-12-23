# Audio page rebuilt as a touring-mixer app (Mixer and Processing views)

- Owner: Claude (Audio thread)
- Date: 2026-12-23
- Scope: look and function of the Audio page after three public product pages the user named as references (a mixing app for X32-class consoles, a console iPad app, a control-surface app). Layout and behaviour only: no code, assets or branding copied. The avid.com page could not be opened from this environment (host not allowed), so that reference was not read.

## What it does now
Mixer view (`Mixeur`): 16 strips per layer plus the main fader always on the right. Each strip: coloured tag, gain readout and trim slider, flags (+48, phase, gate, EQ, comp), three small curves (gate, EQ, compressor, each opens the Processing view on its tab), coloured name tag, Mute, Solo, pan, fader with dB scale, dB readout, number. Right rail: Fine, Mute Enable, Mix 1-3 and IEM 1-3 (faders show the sends to buses 1-6), and layer buttons (Ch 1-16, Ch 17-32, Aux in, Mix, Mtx/Main, DCA).
Processing view (`Traitement`): EQ graph with four draggable band handles (drag = frequency and gain, wheel = Q, double-click = 0 dB), Gate / PEQ / Compressor tabs, numeric fields, low cut, band types, strip colour, gain, +48, phase, the 16 sends of the selected strip on the right, and a row of the layer's strips below.
Faders are a custom pointer control (`audio_fader.rs`): drag, Fine (a quarter of the pointer distance), double-click to 0 dB, arrow keys, ARIA slider.

## Files
- `crates/audio/src/proc.rs` (new): preamp, low cut, 4-band EQ (RBJ biquads), gate, compressor, 16 sends, colour; natural units; console OSC laws at the edge only. `strip.rs`: capabilities per kind, `set_param`, `read_processing`, replies applied by `apply`.
- `crates/app-core/src/audiolink.rs`: `set` takes processing keys; the opening reads go out four at a time with the replies read between them (the burst grew from about 440 to about 1,400 datagrams). `app-dto`: `AudioStripDto.params` (serde default).
- `apps/desktop-ui`: `audio_ui.rs` (rewritten), `audio_proc_ui.rs`, `audio_fader.rs`, `audio_curves.rs`, `audio.css` (all audio styles; the old `.mx-*` rules in style.css are now unused and can be deleted by the UI thread), `i18n_en.rs`, `tests/audio_ui.rs`.

## Decisions
- No meters: the link reads no levels yet (the console's meter stream is not implemented), so none is drawn.
- Phantom power and solo stay local: no confident OSC address for them (phantom lives on the head amp, solo on a separate bus).
- Channel colours are data, so `audio.css` defines the console's 16 colours itself, each with text that has at least 4.5:1.
- Mix 1-3 and IEM 1-3 map to buses 1-3 and 4-6.
- Nothing is saved in the project. Saving strips is planned in another thread; it should store `Proc::params()` pairs (stable keys), so this page needs no change when it lands.
- Console value laws (trim, EQ frequency/gain/Q, thresholds, ratio index, send levels) come from community protocol notes: UNVERIFIED on hardware.

## Checks
| Check | Result |
|---|---|
| `cargo test -p cablepath-audio` (24 tests: curves, laws, round trips, hostile replies) | VERIFIED |
| `cargo test -p cablepath-app-core audiolink` (fake console on loopback: reads, writes, trim, phantom not sent) | VERIFIED |
| `cargo test -p cablepath-desktop-ui --lib --test i18n --test audio_ui` | VERIFIED |
| clippy on the four touched crates: no warnings in the new code | VERIFIED |
| wasm builds: demo, and `--no-default-features --features tauri` | VERIFIED |
| `cargo check -p cablepath-desktop-tauri` (GTK libraries installed in the cloud box, empty `dist`) | VERIFIED |
| Chromium (demo build): both views render, fader drag, Fine, double-click, flags, mute, solo, sends on fader, layer buttons, EQ handle drag, tab switch; no console errors | VERIFIED (pictures in `docs/design/audio-*-2026-12-23.png`) |
| Full `cargo test -p cablepath-desktop-ui` (other test files) | NOT RUN: the box ran out of disk linking every test binary; only the files above were run |
| Real console (X32/M32), real Tauri window, Windows, macOS | NOT RUN |
| Mixer on a phone or tablet width | NOT RUN |

## Remaining
- Meters (OSC `/meters` subscription), per-strip names written back to the console, bus names in the Mix layer, strip save in the project, FX returns and mute groups.
- Real-console acceptance, then change the status above.

Exact next step: run the page against a real console (or a second machine running an X32 emulator) on the local network and note which values differ from the protocol notes.
