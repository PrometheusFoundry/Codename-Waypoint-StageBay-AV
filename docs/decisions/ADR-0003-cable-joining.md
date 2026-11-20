# ADR-0003: Joining stock cables when a run exceeds the longest stock length

- Status: **Accepted 2026-11-19** (Mubeen, decision card "When a run is longer than your longest cable, what should the app do?" → "Join the fewest cables").
- Deciders: Mubeen (product owner); GIDEON (proposal)

## Context
Stock lengths now come from the TKNL inventory per cable family (PR #19), in feet. Long runs are common: a 40 m (131' 2 13/16") XLR run exceeds the longest XLR3 (100'). Today the engine returns `STOCK_EXCEEDS_MAX` and the route is unresolved. Crews join cables in practice (100' + 50').

## Decision
New selection policy `SmallestAtLeastRequired` stays the first choice. Only when **no single stock length** is ≥ the required length does the engine join cables:

1. **k = fewest pieces.** k is the smallest count such that k × (longest stock) ≥ required.
2. **Among all multisets of k catalog lengths** whose sum ≥ required, choose the one with the **smallest sum** (least excess).
3. **Ties:** the one whose pieces, sorted longest first, are lexicographically longest (fewer short pieces, e.g. 100'+50' over 75'+75' when both sum to 150').
4. **Cap:** k ≤ `MAX_JOINED_PIECES = 8`. Above that the route stays unresolved with `STOCK_EXCEEDS_MAX` (a run that needs more than 8 cables is a spool or design question, not an automatic answer).
5. **Joints:** k − 1. Each joined result adds one **Warning** finding `STOCK_JOINED` naming the pieces and the joint count, so the reviewer sees it. The required length itself is **unchanged**. No length is added for joints; any joint allowance would be a separate approved routing rule.
6. Inventory **counts are not considered** (display only). Availability checking is future work.
7. All arithmetic is integer µm with checked addition. An overflow gives `TOTAL_OVERFLOW` and unresolved, never a wrap.

The result type becomes:
`StockSelection::Selected { length, catalog_revision }` (one piece, unchanged), or the new `StockSelection::Joined { pieces: Vec<Length> /* longest first */, catalog_revision }`. The takeoff summary counts each piece as one stock item of its length. The margin is the sum of pieces − required (core value).

## Consequences
- Lengths stay deterministic and traceable: the same input gives the same pieces.
- Golden tests are required before the UI uses it. Each case is computed by hand in the test comment, with synthetic catalogs and lengths in feet.
- The UI shows "100' + 50' (1 jonction)", plus the warning, and stays **resolved** when the joining succeeds.
