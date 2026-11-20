# FORGE handoff: ADR-0003 cable joining

Owner: FORGE (Sonnet). Date: 2026-11-20. Branch: feat/cable-joining (local commit, not pushed).

## Scope
Implement ADR-0003 (accepted): when no single stock length fits, join the fewest catalog cables.

## Files changed
- crates/domain/src/lib.rs: `StockSelection::Joined`, `MAX_JOINED_PIECES = 8`, codes `STOCK_JOINED`, `TOTAL_OVERFLOW`,
  `join_fewest` (integer um, checked adds, bounded DFS), `summarize` counts each piece and margin = sum - required.
- crates/domain/Cargo.toml: version 0.1.0 -> 0.2.0 (ENGINE_VERSION). Cargo.lock follows.
- crates/app-dto/src/lib.rs: `StockSelectionDto::Joined { pieces_um, catalog_revision }` (tag "Joined").
- apps/desktop-ui/src: components.rs (`shows_resolved`), details.rs (Touret, trace line), takeoff.rs (Touret column),
  inspector.rs (Formule pieces + margin caption), format.rs (`format_joined`, `joint_label`).
- fixtures/*.json: engine_version 0.1.0 -> 0.2.0 (they must equal engine output).
- Tests: crates/domain/tests/golden.rs (11 new), crates/app-dto/tests/dto.rs, crates/app-core/tests/inventory_session.rs,
  apps/desktop-ui/tests/render.rs.

## Decisions
- Algorithm: k = ceil(required / longest) (no overflow: required <= 2^53). k > 8 -> STOCK_EXCEEDS_MAX error.
  Otherwise search k-piece multisets (longest first), keep smallest sum >= required, tie -> lexicographically longest list.
- The overflow branch (`TOTAL_OVERFLOW`) is defensive: with longest < required <= 2^53 it is unreachable in practice.
- The joined warning message states pieces in um and the joint count (English, like other core messages).
- Margin caption for joined reads "somme des tourets moins longueur requise". Badge unchanged. UI does no arithmetic
  (joint count = pieces.len()-1 only).

## Golden cases (all PASS)
single fits (50' for 40'); XLR3 {10,25,50,100} 131.2' -> [100,50]; tie {50,75,100} 140' -> [100,50];
{100} 200' -> [100,100] and 200'+1um -> 3 pieces; cap 800' -> 8 pieces, 800'+1um -> STOCK_EXCEEDS_MAX;
near i64::MAX (no panic; 2^52 x2 joins exactly); determinism incl. catalog order; invalid lengths ignored;
STOCK_JOINED warning, required unchanged, resolved; summarize counts pieces, margin 5 720 000 um.

## Changed expectations (ADR changes behaviour)
1. domain golden `required_above_catalog_max_is_an_error`: input 50 m + 1 um -> 400 m + 1 um (8 x 50 m + 1 um).
2. app-core `a_route_longer_than_the_longest_stock_is_stock_exceeds_max` -> `..._joins_cables` (XLR3 40 m now Joined [100',50'],
   resolved 3/3).
3. desktop-ui render `demo_cable_type_sets_the_family_catalog_in_the_result`: the 40 m XLR3 route is Joined, not unresolved.
4. Fixtures and "Moteur 0.1.0" assertion: engine version 0.2.0.
No existing test was weakened otherwise.

## Checks
- cargo test --workspace: PASS. cargo clippy --workspace --all-targets -D warnings: PASS (dist dir created, then removed).
- clippy wasm32 `--features demo` and `--no-default-features --features tauri`, -D warnings: PASS.
- cargo fmt --all --check: PASS. grep `style="` in src: none.
- Browser demo (Playwright, scratchpad forge_join.js): inventory applied, RACK-01 -> SPK-L, XLR3: resolved,
  "Touret 100' 0" + 50' 0" (1 jonction)", trace "Câbles joints : 1 jonction", warning STOCK_JOINED in audit tab,
  takeoff column joined, console errors []. Screenshots: scratchpad/forgee/.

## Known issues / not run
- Tauri real backend not run (no desktop runtime here); DTO and app-core paths are covered by tests.
- Search is bounded by the 8-piece cap but not benchmarked on very large catalogs (dozens of lengths per family).
- Inventory counts are ignored (ADR item 6); no joint allowance added.

## Next step
Review and open a draft PR on top of #19.
