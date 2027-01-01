# Study: Bitfocus Companion (buttons, actions, feedback)

Date: 2027-01-01. Status: PROPOSED, docs only. Purpose: ideas for StageBay. **No code was copied or read into StageBay.**
Licence (read from the project's licence file on GitHub, 2027-01-01, not legal advice): Core is MIT (LICENSE.md part 1) with a contributor agreement (part 2). Companion bundles third-party software under its own licences. Connection modules are separate repos with their own licences, NOT checked. **Reuse verdict: ideas only. Any module reuse needs its own licence check.**
Verification: only the public README and licence file were read. Nothing was built or run. Statements marked [NYV] come from general knowledge and are Not Yet Verified. Project doc sites were not reachable from the cloud environment.

## What it is
Open-source hub that maps surfaces (Stream Deck style, web buttons) to actions on 700+ device and software modules (README). A fuller earlier audit exists: `../software-audits/companion.md` (source read at a pinned commit). This note does not repeat it.

## Ideas for StageBay (beyond the audit)
- Separation of action (what to send), feedback (what state to show) and variable (named value). Same separation as our planned / sent / confirmed command states (ADR-0020): a button shows feedback from the device, not just that a command left.
- One stable address per pressable thing, usable from a device, a protocol line and a trigger.
- Modules declare capabilities, config and connection state. Matches the adapter trait in the show-control plan.
- Import/export of a whole configuration as one file.

## Will NOT copy
Module code, button page format, action ids.

## Fit with cue fields
trigger, execution state (from the ledger), related equipment (device module id).

## Open [NYV]
Licences of individual modules we might talk to. StageBay must work with Companion absent.
