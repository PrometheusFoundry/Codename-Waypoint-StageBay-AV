# UI contract for the calculation result (ADR-0002: Tauri 2 + React/TS)

- **Status:** PROPOSED (GIDEON, 2026-10-25). It corrects the NVIDIA draft from DT-010, which is held in Obsidian on the PC and is UNVERIFIED.

## Rules the UI must keep
1. The UI never computes a length. It only displays the core's `required_length`, `measured_path` and `stock`. It does no front-end sums.
2. Lengths cross the Tauri boundary as integer micrometres (`number`, safe because the core caps at 2^53 um). Metres are formatted for display only: `(um / 1e6).toFixed(3)`.
3. When a value is unresolved it is `null`, and the UI shows **UNRESOLVED** with the blocking findings, never a number or a dash that reads like zero.
4. Findings are sorted Error, then Warning, then Info, keeping the core's order within each severity.
5. Tauri 2 imports come from `@tauri-apps/api/core` (`invoke`). The NVIDIA draft used the Tauri 1 path.
6. The UI sends no fabricated sample data. Example routes come only from `fixtures/synthetic/`.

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
export interface Finding { severity: Severity; code: string; subject: string; message: string }
export type StockSelection =
  | { type: "Selected"; length_um: Um; catalog_revision: string }
  | { type: "Unresolved" };
export interface CalculationResult {
  engine_version: string;
  route_id: string;
  contributions: Contribution[];
  measured_path_um: Um | null;
  required_length_um: Um | null;
  stock: StockSelection;
  findings: Finding[];
  resolved: boolean; // computed by the core (is_resolved), never by the UI
}
```

## Tauri command
```rust
#[tauri::command]
fn calculate_route(project_id: String, route_id: String) -> Result<CalculationResultDto, String>
```
The command loads the route, rules and catalog from the local project store by id, so the UI never sends geometry or lengths. The DTO is a serde mirror of the domain types. Serde stays out of `cablepath-domain`; it lives in the app crate.

## Layout (kept from the NVIDIA draft)
Three columns: route list | auditable sum (contributions, then measured path, required length and selected stock) | findings panel with errors first. At phone or narrow widths the columns stack.
