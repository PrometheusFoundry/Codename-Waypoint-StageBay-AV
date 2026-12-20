# ADR-0009: LED wall module, a Rust port of ledwalltool

- Status: **Accepted for the core** (Mubeen asked repeatedly, 2026-12-20: integrate the whole repository). Later slices follow in stacked draft PRs.
- Date: 2026-12-20
- Deciders: Mubeen (request); GIDEON (design and tests)

## Licence (VERIFIED)
`samandrsn/ledwalltool` carries an MIT licence (`LICENSE`, Copyright (c) 2026 Sam Anderson), read on 2026-12-20 at the cloned commit of default branch. MIT allows copying, modification and redistribution if the copyright and permission notice stay with the copies. We keep both: `docs/third-party/ledwalltool-LICENSE.txt`, a header in every ported source file, and the upstream `DISCLAIMER.md` beside it. The app's About/Reports must carry "for planning only" (slice 5).

## What it is
A Swift/SwiftUI macOS app (about 10,700 lines of Swift plus a 3,000-line `WallKit` package with its own tests). `WallKit` is pure logic and ports cleanly. The SwiftUI views, SceneKit 3D, PDF/AppKit rendering and Xcode project cannot run on Windows/Linux and are not ported as code.

## Decision
Port the planning logic natively to Rust in a new crate `cablepath-ledwall` (pure, offline, no float maths, integer micrometres/grams/milliamps/millihertz, structured findings instead of prose so French and English text lives in the UI layer). Rebuild the screens in Leptos inside a **Video & LED** workspace. No network call (upstream's GitHub update check is dropped).

| ledwalltool piece | Fate | Slice |
|---|---|---|
| `Catalog` (67 panels, 27 processors, mode overrides) | **Ported as data**, verified flags kept | 1 (this PR) |
| `Model` wall/processor/settings, `Analysis` (resolution, size, weight, power, port capacity, circuits, 2-3-4-fer, Socapex, phase balance, checks) | **Ported** | 1 |
| `Routing` (all 9 patterns, chunking, recommend, center-out) | **Ported** | 1 |
| Split walls (feeds, zones, inside one canvas), rigging hardware, fiber/CVT10 and backfeed lines, per-circuit fer, feeder size | **Ported** | 2 |
| `Geometry` (curves, hinges, headers, corner wings, matrices) | **Reimplemented** without float drift where lengths feed results; render-only floats allowed for the 3D view | 2 |
| Inputs / media servers, mosaic, `Comp` (stage layout, slices, mask) | **Ported** | 2 |
| `Equipment` placement, `CableLengths` (route plus slack plus service loop, stock rounding) | **Reimplemented** on StageBay's `Length` and explainable-length rules: route, slack, loops, stock each recorded, imperial default | 3 |
| Cable schedule, BOM, pull list | **Ported**, merged with StageBay pull list/takeoff exports | 3 |
| `Labels` (templates, Avery sheets, colours by screen/port/distro/phase/fiber) | **Reimplemented** on the existing `crates/labels` | 4 |
| SwiftUI views (Map, Resources, Comp, Labels designer, Inspector, Export) | **Reimplemented** in Leptos, dark Resolve-style shell | 5 |
| Drawing set PDF, pixel map, mask PNG, CSV | **Reimplemented** through `crates/export` | 6 |
| `.ledwall` project file | Read-only import adapter (data, never code), later | 6 |
| SceneKit 3D view | **Left for later**: canvas/WebGL view over the same geometry | after 6 |
| Update check, About, WhatsNew, Xcode project, icons | **Left out**: network or macOS packaging, not needed | n/a |

## Floating point in geometry
`geometry` uses f64 rigid transforms (sin/cos) and is the only floating-point code in the crate. Every value leaving it is rounded to whole micrometres (`to_um`) before any length is computed, so estimates, stock rounding and totals are integer and repeatable. Cross-platform last-bit differences in trigonometry can change a point only at the 1 um level; this is a known limit, not tested on Windows or macOS.

## Rules kept
- Lengths and totals come only from the engine; missing evidence stays unresolved. Port capacity maths floors, circuit currents round up (never hide an overload by rounding).
- Spec figures are planning inputs. `verified: Some(false)` stays visible in the UI as "check specs".
- Signals are never created lazily in Effects (UI slice). Imperial default, French default with English entries.

## Checks
Golden tests in `crates/ledwall/tests/golden.rs`: expected numbers derived by hand from the rules (for example 525,000 px / 36,864 px = 14 panels per port; 3,328 W / 120 W = 27 per circuit), plus coverage of every pattern x chunking. The upstream Swift tests were read, not run (no Swift toolchain here).

## Known gaps
No manual comparison against the Swift app has been done (it needs a Mac). Parity is claimed only for what the golden tests demonstrate.
