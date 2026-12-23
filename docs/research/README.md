# Reference software research (spec sections 24 to 26)

Status: PROPOSED, docs only, no code changes. Owner of this index: GIDEON, research assembly. Date: 2026-12-20.
Source: Mubeen's master spec, section 21 to 26 (17 reference applications), message of 2026-12-20.

Section 26 asks for a reverse-engineering study before development. This folder holds the result. It does **not** claim that any third-party application was recreated, and it does not claim hands-on testing that was not done.

## Layout

```
docs/research/
  README.md                    this file: conventions and status
  software-audits/<app>.md     one audit report per application
  feature-matrix/<app>.csv     one CSV per application, section 26.5 columns
  feature-matrix.xlsx          built from the CSVs by scripts/build-research-workbook.py (master, one sheet per app, summary, licensing)
  licensing-questions.csv      open licensing questions, also a sheet in the workbook
  architecture-analysis.md     existing state, shared services, expanded architecture
  integration-strategy.md      A/B/C classification, protocol and API assessment, file formats, licences, improvement opportunities
  development-roadmap.md       phases, testing and verification strategy
```

Each thread adds only its own `software-audits/` and `feature-matrix/` files. The assembly step builds the workbook from the CSVs, so no two pull requests touch the same file.

File names for the 17 applications: `officeav`, `i-miss-my-cue`, `davinci-resolve`, `gearconnect`, `qlab`, `resolume`, `mixing-station`, `playbackpro`, `madmapper`, `touchdesigner`, `autocad`, `vectorworks`, `companion`, `obs`, `dante-controller`, `ableton-live`, `waypoint`, `ledwalltool`.

## CSV columns (section 26.5, in this order)

Reference Software, Workspace, Feature, Description, Workflow, Technical Requirements, Integration Method, CablePath Destination, Implementation Priority, Development Status, Verification.

- **Integration Method**: `Native`, `API`, `Protocol`, `Repository`, `File exchange`, or `Reference only` (studied, not integrated). A row that only talks to a third-party product is never `Native`.
- **Implementation Priority**: Critical, High, Medium, Low.
- **Development Status**: Not Started, In Progress, Complete. Status describes StageBay, not the reference product. A status that came from a handoff or a roadmap and was not re-checked says so in Verification.
- One independent feature per row. No generic "everything else" rows.

## Evidence labels (section 26.4)

Every claim carries exactly one of these in the **Verification** column or in the audit text:

| Label | Meaning |
|---|---|
| Source-code verified | Read in actual source (StageBay's own repository, or an open-source repository) |
| Hands-on tested | The application was run and the behaviour tried. **None of the rows here carry this label**: the research sessions run in a cloud container with no reference application installed |
| Documentation verified | Read in an official manual, specification or vendor page on 2026-12-20, named in the row |
| Behaviour observed | Seen in a screenshot or recording of the product. None used here |
| Not yet verified | Not read, or only seen as an index entry. Needs a source before anyone relies on it |

Where a StageBay status comes from `docs/roadmap/master-spec-2026-12-20.md` or a handoff, the row says "per roadmap" or "per handoff"; a handoff is context, not proof (CLAUDE.md).

## Legal limits followed

- Official public documentation, manuals, vendor feature pages, public specifications and open-source repositories only.
- No scraping, no login, no bypass of licensing, authentication or DRM, no extraction of proprietary code or assets. Short facts are paraphrased.
- No proprietary file format is claimed to be supported or compatible. Similar names are never assumed compatible.
- Licensing is recorded per application. Where a licence or terms page was not read, the audit says so.

## Applications and audits

The reference set includes OfficeAV and I Miss My Cue, alongside DaVinci Resolve, GearConnect, AutoCAD, Vectorworks, QLab, Resolume Arena, PlaybackPro, MadMapper, Ableton Live, Mixing Station, TouchDesigner, Companion, OBS Studio, Dante Controller and LED Wall Tool. Research entries must distinguish documented facts from unverified assumptions; no hands-on testing is implied unless explicitly recorded.

## Rebuilding the workbook

`python3 scripts/build-research-workbook.py` reads `feature-matrix/*.csv` and `licensing-questions.csv` and writes `feature-matrix.xlsx`. It needs `openpyxl` (MIT, developer tool only, no network, not shipped with the app). Edit the CSVs, never the workbook. `.gitignore` excludes `*.xlsx` to keep client files out, with one exception for this research workbook.

## Next

Section 26.9 says development does not start until Mubeen has reviewed the findings and the architecture. See `development-roadmap.md` for decisions needed and hands-on sessions that are NOT RUN.
