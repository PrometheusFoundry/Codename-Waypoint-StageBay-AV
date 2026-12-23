# tungstenite

- Purpose: carries a cue's sound between the playback page and the VST3 helper, past the window's own thread (`crates/showplayer/src/link.rs`). Written by hand, the WebSocket handshake would need SHA-1 and framing code of our own.
- Version: 0.30.0, only the `handshake` feature (no TLS, no async runtime). Licence: MIT OR Apache-2.0. New in the lock file with it: `data-encoding`, `sha1` 0.11 and the RustCrypto crates `sha1` needs, all MIT OR Apache-2.0 (`data-encoding`: MIT).
- Boundary: listens on 127.0.0.1 only, on a free port, from the first plug-in cue on. A visitor needs the random key in the address and must come from the playback page. Without the link the sound goes as requests, as before.
- Offline: yes, no network request leaves the computer.
- Maintenance: small and widely used; the only calls are accept, read and send.
