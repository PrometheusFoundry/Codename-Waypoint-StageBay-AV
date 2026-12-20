# Software audit: Dante Controller (and the Dante ecosystem)

Date: 2026-12-20. Owner: GIDEON, research group C (Claude Sonnet 5.5 session, no subagents). Status: PROPOSED, docs only. Feature rows: [`feature-matrix/dante-controller.csv`](../feature-matrix/dante-controller.csv).

**Verification tags.** `[SRC]` source-code verified, `[DOC]` documentation verified, `[OBSERVED]` behaviour observed, `[HANDS-ON]` hands-on tested, `[NYV]` not yet verified, `BLOCKED` source could not be reached. Dante is closed source and nothing was run, so only `[DOC]`, `[NYV]` and `BLOCKED` appear.

## Rules followed (Audinate)

Spec section 21 says to respect the licensing and technical restrictions of Dante software and APIs. This audit therefore:

- uses only public product pages on `www.getdante.com`, short facts and paraphrase, no copied text beyond a few words;
- does not reverse engineer Dante Controller, drivers, firmware or the network protocol, and does not document undocumented traffic;
- notes that the site's terms say site information must not be used for commercial purposes, so nothing here is a product claim to customers;
- invents no API: the only API described is the Dante Managed API named on the vendor's page.

## Sources and what was blocked

Read 2026-12-20: `getdante.com` home, Dante Controller, Dante Virtual Soundcard, Dante Domain Manager, Dante Managed API, Products, and Terms & Conditions.

`BLOCKED`: `support.getdante.com` (Controller user guide, FAQs; the proxy refused the host), `auth.audinate.com`, and `www.audinate.com/legal/software-licensing/`. That last host was allowed for the session during this work, but the site itself answered 403 Forbidden to an automated client. `dev.audinate.com` timed out and the one guide path tried returned 404. So the Controller user guide, the Dante software licence terms and the Managed API guide were **not read**. Every claim that would come from them is `[NYV]`.

## 1. What it is

Dante is Audinate's networked audio (and, with Dante AV, video) technology. Dante Controller is free software for macOS and Windows that acts as the virtual patchbay and configuration hub for Dante devices. `[DOC]`

**Integration class: B, external integration, documentation-first.** StageBay does not talk to Dante devices directly and does not reimplement Dante. It can document Dante systems (devices, channel names, intended subscriptions, clock plan) and, later, use the supported Managed API where the user has the paid software that enables it.

## 2. Interface `[DOC]`

Controller shows all devices in one view, with names and channels editable, a routing view for subscriptions, a health view with device status, latency, clock stability and bandwidth, and a preset function. Layout, shortcuts and view names were not read. `[NYV]` Dante Preset Creator is a free web tool that creates presets offline. `[DOC]`

## 3. Functional inventory

14 rows in the CSV: discovery, naming, subscriptions, health, presets, clocking (not read), identification (not read), Dante Virtual Soundcard, Domain Manager, Managed API, vendor modules, AES67.

## 4. Technical architecture

Not published in the pages read. Settings and routing are stored in the devices, so the system runs with Controller closed. `[DOC]` Everything else, including discovery transport, clocking protocol, and redundancy, is `[NYV]`.

## 5. Algorithms

None published in the pages read. Do not infer clocking or latency algorithms. `[NYV]`

## 6. File formats

Presets exist and can be imported and exported; the format is not described in the pages read. `[NYV]` Do not assume a preset is human-readable. If StageBay later imports one, it needs a user-supplied sample and a read-only adapter.

## 7. Integration and API

| Item | Detail | Tag |
|---|---|---|
| Dante Managed API | GraphQL; control and monitor subscriptions; free for Dante Domain Manager, Dante Director and Dante Connect customers; user guide on the vendor page | `[DOC]` (guide not read) |
| Pre-built integrations | Crestron control module, AMX control module, Bitfocus Companion integration (Domain Manager 1.5 or later) | `[DOC]` |
| Dante Domain Manager | server software: domains, user access with LDAP and Active Directory, dashboard alerts, audit log, cross-subnet routing, GPS clock | `[DOC]` |
| Dante Virtual Soundcard | ASIO and WDM on Windows, Core Audio on macOS; up to 192 kHz and 32 bit; Pro up to 128x128 at 96 kHz with VM support and unicast clocking | `[DOC]` |
| AES67 | one product page mentions loudspeaker support for Dante and AES67 streams; Dante's own AES67 mode documentation was not read | `[NYV]` |
| Open protocols | no public protocol specification for Dante itself was found in the pages read | `[NYV]` |

## 8. Workflows (not hands-on)

Connect to the Dante network, see devices, name them, subscribe channels, save a preset, close Controller. `[DOC]` For StageBay the realistic job is the document side: a Dante device table with channel labels, a subscription matrix as design intent, and a diff against a preset if a format is ever available.

## 9. What it does poorly (docs-based, marked)

- Control through the supported API needs paid management software; Controller itself is local and manual. `[DOC]`
- Presets are meant to back up a live system but the vendor pages do not describe an open format. `[DOC]`
- Documentation of a Dante system (who listens to whom, which clock) is not a built-in deliverable. `[NYV]` StageBay's System Designer can own that as the document of record.

## 10. Licensing

Controller is free to download. The software licence and redistribution terms (`audinate.com/legal/software-licensing/`) were `BLOCKED`, so StageBay must not bundle, redistribute or wrap Controller or DVS and must link users to Audinate's own download. The site terms restrict commercial use of site information. `[DOC]` Managed API access is tied to paid products. `[DOC]`

## 11. Verification status and next steps

Public product pages only. Next, on the PC: install Dante Controller (free), read its built-in help, record the screens, and read Audinate's licence page in a browser. Ask Mubeen whether TKNL owns Domain Manager or Director, since that decides whether the Managed API path is real.

## Sources (fetched 2026-12-20)

`https://www.getdante.com/`, `/products/software-essentials/dante-controller/`, `/products/software-essentials/dante-virtual-soundcard/`, `/products/network-management/dante-domain-manager/`, `/products/network-management/dante-managed-api/`, `/products/`, `/legal/terms-conditions/`.
