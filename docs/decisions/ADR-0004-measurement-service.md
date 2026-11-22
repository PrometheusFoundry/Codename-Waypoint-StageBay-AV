# ADR-0004: One measurement service, integer micrometres, per-drawing scale

- Status: **Accepted for the engine** (spec 7A "Dual measurement systems", sent by
  Mubeen 2026-11-22). Persistence and UI wiring follow in later PRs.
- Date: 2026-11-22
- Deciders: Mubeen (spec); GIDEON (design and tests)

## Context

Spec 7A makes metric and imperial mandatory everywhere: entry in any unit,
display in any style, per-drawing units, two-point calibration, mixed-unit
sums, and no cumulative conversion error. The engine already stored every
length as integer micrometres, but parsing lived in the UI (feet-inches only),
formatting was split between `app-dto` and the UI, and a drawing's scale was
only the DXF `$INSUNITS` header: an unknown header left every leg unresolved
with no way to confirm or calibrate.

## Decision

1. **Canonical unit stays integer micrometres** (`Length`), not metres in a
   float. The spec says "prefer a canonical unit such as metres with adequate
   precision"; micrometres meet that intent better because every unit we
   support has an exact integer factor (1 in = 25 400 um, 1 ft = 304 800 um,
   1 yd = 914 400 um, 1 km = 10^9 um). Metric and imperial values therefore
   convert and add with **zero** error, and switching systems any number of
   times cannot drift. Sums stay capped at 2^53 um (M2 decision).
2. **One service**: `cablepath_domain::measure` owns
   - `parse_length(text, default_unit)`: metric and imperial, compound
     feet-inches, fractions to any denominator, `'`/`"` and curly primes,
     comma decimals, English and French unit words. Refuses instead of
     guessing (missing unit with no default, mixed systems, decimal feet with
     inches, 12+ inches beside feet, `80' 8`). Keeps the text as typed
     (source reference) and flags a sub-micrometre value (`1/32"`) as inexact.
   - `format_length(um, LengthFormat)`: mm, cm, m, km, yd, decimal feet,
     decimal inches, feet + decimal inches, feet + fractional inches,
     fractional inches; 0 to 6 decimals; fractions 1/2 to 1/64; rounding Up
     (default), Nearest or Down; `'`/`"` or `ft`/`in`. Integer arithmetic.
     Returns whether the text is exact, plus a marker (up, approx, down) so a
     rounded figure never reads as exact.
   - `MeasurementSettings`: project system, a display format per system
     (switching back restores the user's choices), input unit for bare
     numbers, cable length unit, drawing-unit hint. Defaults: imperial,
     feet-inches to 1/16 in rounded up (decision 2026-11-18).
   - `DrawingScale` per drawing/page: `Unknown` (never assumed), `Units`
     (file header or user-confirmed), or `Calibrated` (two picked points and
     a typed distance in any unit). One rounding step to the micrometre.
   `app-dto::units::format_feet_inches` and the UI's length parser now
   delegate to it; their old formulas are gone (a regression test compares
   the new formatter with the old feet-inches code on 20 000 values).
3. Display rounding never feeds back into a calculation: stock selection and
   validation compare exact micrometres (tested: 100 ft + 1 um picks 150 ft
   even though the nearest-1/16 text reads 100' 0").

## Spec examples corrected

Two figures in the 7A text do not match 24.6 m exactly. 24.6 m is
968.5039 in, so it is **80 ft 8.5 in** (not 8.4 in) to one decimal and
**80 ft 8 1/2 in** (not 8 3/8 in) to the nearest 1/8 or 1/16; rounded up to
1/16 it is 80' 8 9/16". 80.71 ft and 968.50 in are correct. Tests use the
computed values.

## Consequences

- Stage 2 (2026-11-22) persists `MeasurementSettings` and each drawing's `DrawingScale` in
  the project store (new migration), route `cablepath-cad` tracing through
  `DrawingScale` so unit confirmation and calibration re-measure every route,
  replace the UI `UnitMode` with the settings, and add export unit choice.
- Inventory CSV still reads whole feet with its own constant (exact, same
  factor); fold it into the service when the cable library work starts.
