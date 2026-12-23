# Handoff: ledwalltool parity, remaining rows (2026-12-23)

- Owner: Claude (Sonnet 5.5). No named subagents invoked. Skills: none invoked.
- Scope: the five gaps left after the LED wall status handoff of 2026-12-22.
- Source checked against: the repository's own port and the parity matrix. ledwalltool is a Swift macOS app and was NOT RUN; the upstream source is not in this container, so behaviour is checked by golden-style tests written here, not against the Swift app.

## Changes (all on one branch, draft PR)
1. Per-hinge and row angles: `Wall::set_col_angle/set_row_angle/col_angle/row_angle`, clamp +/-90 deg, trailing zeros dropped, `resize` drops hinges that no longer exist. Inspector group "Angles per hinge".
2. Rig items: `RigItem::new/columns_text/parse_columns` (1-based, out-of-range is an error, never dropped). Inspector group "Rigging": add, edit, remove, attach-point count. Weight and parts list already used `rig`.
3. Comp view: `comp::comp_svg`; new Comp tab with wall X/Y, hide, back to auto, comp size, overflow warning and slice table.
4. Label element editor: `LabelTemplate::duplicate/next_custom_id/move_element`, `LabelColor::kind_index/from_kind`; `ledwall_label_editor.rs`. Built-ins are never edited; copies live in `LedProject::label_templates` (already persisted, no migration).
5. 3D view: `view3d::scene_svg` (orbit camera, painter's sort, perspective). Not WebGL. Above 12,000 panels, walls draw as one strip per column.
No migration numbers used; no change to style.css or shell layout.

## Checks
- VERIFIED (Linux): `cargo test -p cablepath-ledwall`, desktop-ui `i18n` and `ledwall_ui`, clippy -D warnings, fmt, wasm32 check.
- NOT RUN: a real window (drag-orbit, range sliders, text editing in the Labels tab), Windows/macOS, comparison with the Swift app, printing label sheets, full desktop-ui suite (disk allowance; only the LED wall and i18n tests were run).

## Known limits
- Label image elements are not drawn or editable; the 3D view has no picking, equipment is boxes, the floor is not drawn.
- Custom label templates are not yet used by the CSV/PDF label exports (they use the built-in for each cable's medium).

## Exact next step
Open the app on the PC, walk the Video & LED page (Inspector, Comp, Labels, 3D view tabs), and fix what a real window shows. Then: use custom templates in exports, label image elements, pixel-map/PDF items still PLANNED in the matrix.
