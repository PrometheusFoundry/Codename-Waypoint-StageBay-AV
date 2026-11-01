# UI contract for the calculation result (ADR-0002: Tauri 2 + React/TS)

- **Status:** PROPOSED (GIDEON, 2026-10-25). It corrects the NVIDIA draft from DT-010, which is held in Obsidian on the PC and is UNVERIFIED.

## Rules the UI must keep
1. The UI never computes a length. It only displays the core's `required_length`, `measured_path` and `stock`. It does no front-end sums.
2. Lengths cross the Tauri boundary as integer micrometres (`number`, safe because the core caps at 2^53 um). Metres are formatted for display only, with integer arithmetic (no floats), rounding half away from zero to the millimetre: 999_999 um shows `1.000 m`, 1_500 um shows `0.002 m`. A value that rounds to zero shows `0.000 m` with no sign by design (so -1 um shows `0.000 m`).
3. When a value is unresolved it is `null`, and the UI shows **UNRESOLVED** with the blocking findings, never a number or a dash that reads like zero. `measured_path_um` and `required_length_um` must be present in the JSON: an explicit `null` means unresolved, a missing key is a deserialize error. A result is shown as resolved only when `resolved` is true AND measured path, required length and a selected stock are all present; otherwise the route badge says UNRESOLVED and the breakdown shows a **NOT RESOLVED** marker plus the Error findings, even when numbers exist (for example `STOCK_CATALOG_INVALID`). Segments the core could not measure arrive in `unresolved_segments` and are shown as rows marked UNRESOLVED instead of a length.
4. Findings are sorted Error, then Warning, then Info, keeping the core's order within each severity.
5. Tauri 2 imports come from `@tauri-apps/api/core` (`invoke`). The NVIDIA draft used the Tauri 1 path.
6. The UI sends no fabricated sample data. Example routes come only from the generated synthetic fixtures in `apps/desktop-ui/fixtures/`. They are compiled in only with the `demo` feature (default for the browser/trunk build, off for the Tauri build) and the screen then shows a **SYNTHETIC SAMPLE DATA** banner.

## Result types (Rust `cablepath-app-dto` is authoritative since 2026-10-25)
The Leptos UI (ADR-0002 amendment) uses the Rust types in `crates/app-dto` directly. The TypeScript below is a historical description of the same JSON shape, kept for reference only; do not maintain it separately.
```ts
export type Um = number; // integer micrometres
export type Severity = "Info" | "Warning" | "Error";
export type RuleKind = "VerticalTransition" | "Slack" | "ServiceLoop" | "Allowance";
export type ContributionSource =
  | { type: "Segment"; segment_id: string; source: string }
  | { type: "Rule"; rule_id: string; kind: RuleKind; revision: number };
export interface Contribution { label: string; source: ContributionSource; length_um: Um }
export interface UnresolvedSegment { segment_id: string; source: string; reason: string }
export interface Finding { severity: Severity; code: string; subject: string; message: string }
export type StockSelection =
  | { type: "Selected"; length_um: Um; catalog_revision: string }
  | { type: "Unresolved" };
export interface CalculationResult {
  engine_version: string;
  route_id: string;
  contributions: Contribution[];
  unresolved_segments: UnresolvedSegment[]; // route order; never counted in the sum
  measured_path_um: Um | null;
  required_length_um: Um | null;
  stock: StockSelection;
  findings: Finding[];
  resolved: boolean; // computed by the core (is_resolved), never by the UI
}
```

## Tauri commands (DT-014)
```rust
#[tauri::command]
fn list_routes() -> Vec<RouteSummary>            // RouteSummary { route_id, label }, stable order
#[tauri::command]
fn calculate_route(route_id: String) -> Result<CalculationResultDto, AppError>
```
Both delegate to `cablepath_app_core::ProjectSource`. `list_routes` returns the selectable routes in a deterministic order; `calculate_route` loads that route's segments, rules and catalog from the project by id (the UI never sends geometry or lengths) and returns the DTO. An unknown route id is an error (`"unknown route id: <id>"`, serialised as a string), never a guess. From Rust/wasm the UI calls `window.__TAURI__.core.invoke` (`app.withGlobalTauri: true`); the JS argument key is `routeId`, which Tauri maps to `route_id`. The DTO is a serde mirror of the domain types. Serde stays out of `cablepath-domain`.
Until the SQLite project store exists the shell serves `SyntheticProject` (in-memory, synthetic, every label starts with "SYNTHETIC"); the earlier `project_id` argument is dropped because there is a single open project.

## Layout (kept from the NVIDIA draft)
Three columns: route list | auditable sum (contributions, then measured path, required length and selected stock) | findings panel with errors first. At phone or narrow widths the columns stack.
