# Handoff: ACadSharp fact check (ADR-0001 direct DWG reading candidate)

- **Date:** 2026-10-24
- **Milestone/task:** ADR-0001 support, bounded fact check on ACadSharp (.NET DWG/DXF library)
- **Status:** Done, with gaps. Entity-level and $INSUNITS claims are unverified.

## Scope and acceptance criteria
Verify from primary sources (GitHub repo, LICENSE, README, NuGet): license, DWG/DXF versions, entity and layer/block support, $INSUNITS, latest release, target frameworks, network/telemetry, limitations. Each fact cited or marked "unverified".

## Files changed
- Created: `docs/handoffs/haiku-acadsharp-check-2026-10-24.md` (this file only). No other files edited. Git not touched.

## Decisions and rationale
- Reported the NuGet listing as the source of truth for latest version and target frameworks, because the GitHub releases page was stale.
- Did not infer entity support from the README. The README gives no entity list.

## Facts verified (with sources)
1. **License:** MIT (no SPDX expression shown on NuGet). Copyright (c) 2021 Albert Domenech. MIT permits bundling in proprietary apps, subject to keeping the notice. Sources: https://raw.githubusercontent.com/DomCR/ACadSharp/master/LICENSE ; https://www.nuget.org/packages/ACadSharp ; https://github.com/DomCR/ACadSharp
2. **DWG read:** AC1014 through AC1032. AC1009 and AC1012 are not read. AC1021 is read-only (no write). DWG write: AC1014, AC1015, AC1018, AC1024, AC1027, AC1032. Source: https://github.com/DomCR/ACadSharp/blob/master/README.md (compatibility table). Release-year mapping for AC codes is unverified here.
3. **DXF:** Read and write, ASCII and binary. Reads all listed versions AC1009 to AC1032. Writes all except AC1009. Source: README and https://github.com/DomCR/ACadSharp
4. **Latest release:** NuGet shows 3.8.0, "Last updated 9/21/2026". GitHub releases page shows v3.7.1 (18 Aug, marked Latest), v3.6.51 (29 Jul), v3.6.35 (26 Jun). Years not shown on GitHub. Sources: https://www.nuget.org/packages/ACadSharp ; https://github.com/DomCR/ACadSharp/releases
5. **Target frameworks:** net8.0, net9.0, net10.0 (no dependencies); .NET Standard 2.0 and 2.1; .NET Framework 4.8 (System.Memory, System.Text.Encoding.CodePages dependencies on the netstandard/netfx targets). Source: https://www.nuget.org/packages/ACadSharp

## Facts unverified
- **Layers:** README says it can read and modify Blocks, Layers and Styles tables. Source: README. Reading details unverified.
- **INSERT with ATTRIB, LWPOLYLINE, POLYLINE, LINE:** not confirmed. GitHub `src/ACadSharp/Entities` returned robots-disallowed. README gives no entity list.
- **$INSUNITS:** not confirmed. GitHub `src/ACadSharp/Header` returned robots-disallowed. Not in README.
- **Network access / telemetry:** README and NuGet state nothing. Source code not checked, so "none" is unverified.
- **Limitations for venue drawings:** no limitations are listed beyond the version table. Unverified against real venue DWGs.

## Checks run and results
- WebFetch LICENSE: MIT confirmed.
- WebFetch README and GitHub repo page: DWG/DXF tables confirmed.
- WebFetch NuGet page: 3.8.0 and frameworks confirmed.
- WebFetch GitHub releases: 3.7.1 marked Latest, conflicts with NuGet 3.8.0.
- Two source-tree fetches blocked by robots.txt.
- One web search for INSUNITS and entity examples returned no ACadSharp-specific results.

## Known issues / risks
- Version conflict: NuGet 3.8.0 vs GitHub "Latest" 3.7.1. Pin a version after checking the tags.
- Reading DWG AC1032 (AutoCAD 2018+) requires testing against real venue files. Not done.
- Entity coverage for INSERT/ATTRIB and LWPOLYLINE is the main unknown for the ADR.
- Dependency on a third-party single-maintainer library. Not assessed here.

## Remaining work
- Confirm entity classes (Insert, Attribute, LwPolyline, Line, Polyline) and CadHeader INSUNITS by reading the source directly with `git clone` or the NuGet package contents. Not done here (repo clone was out of scope).
- Confirm no network calls in the package (grep for HttpClient, WebRequest).
- Test-read a sample venue DWG.

## Next exact action
Download the ACadSharp 3.8.0 nupkg from NuGet into a new empty scratch directory, then inspect the entity and header class names in the DLL with a reflection tool, outside the project repo.

## Integration notes for parent/orchestrator
- License is permissive for internal bundling (MIT). Keep the copyright notice in third-party notices.
- Read support covers AC1014 to AC1032. Confirm the venue drawings' AC codes before choosing it.
- Entity and $INSUNITS support is unverified. Do not treat ADR-0001 as confirmed on those points until the next action is done.
