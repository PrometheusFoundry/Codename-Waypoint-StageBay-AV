# Handoff: Timing and sync core — 2026-12-19
New crate `cablepath-timing` (no dependencies): `Cue`, `schedule(start_ms, cues)`, `running(slots, now_ms)` (running cue and ms left; markers of 0 ms never run), `normalize_name`. Whole milliseconds, caller passes `now`, so it is deterministic. Idea from StreamingTimerSync (MIT); no code copied. 3 tests pass; clippy clean.
NOT DONE: storage, any screen, Resi or Companion links (those need a network or a device and are out of scope offline).
Next: store a run of show in the project file and show it as a page with a countdown.
