# Handoff: DWG import spike (GIDEON, 2026-12-19)

Scope: ADR-0008. `cad::dwg` (`is_dwg`, `dwg_to_dxf`, `DwgConversion`), `parse_drawing`, `drawing_as_dxf`; app-core import, project reopen and annotation export accept `.dwg`; UI labels say ".dxf ou .dwg".
Entities read from the synthetic DWG: AttributeDefinition 4, Circle 1, Insert 4, Line 1, LwPolyline 6, Text 2. All paths, equipment and units survived; a traced cable has the same length as from the DXF.
Checks (Linux): see PR. NOT RUN: any real AutoCAD DWG, Windows, installer.
Known gap: `apps/desktop-ui/src/shell.rs` `is_drawing_name` only treats `.dxf` as a drawing name (LED-wall thread owns the shell); `.dwg` names would show as a project folder name in the top bar.
Next: run on an authorised real DWG; add third-party notice to the installer; decide whether to ship.
