# Handoff: Signal flow core — 2026-12-19
New crate `cablepath-signalflow` (no dependencies): `Device`, `Link`, `check()` returns findings OverLimit, Unmeasured, NoLimit, UnknownDevice. Lengths are integer µm from the takeoff. Limits are caller-supplied data; the crate has NO built-in limit (the HDMI/SDI/Dante figures in older docs stay UNVERIFIED until sourced). 1 test passes; clippy clean.
NOT DONE: UI, project storage of devices and links, mapping findings into Validation.
Next: store devices and links in the project file, then show findings in the Validation section.
