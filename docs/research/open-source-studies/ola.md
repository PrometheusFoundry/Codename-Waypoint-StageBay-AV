# Study: OLA (Open Lighting Architecture)

Date: 2027-01-01. Status: PROPOSED, docs only. Purpose: ideas for StageBay. **No code was copied or read into StageBay.**
Licence (read from the project's licence file on GitHub, 2027-01-01, not legal advice): LGPL-2.1 (COPYING). Other directories may carry different licences: check per directory before any reuse. **Reuse verdict: ideas only. No linking or code reuse without a licence review.**
Verification: only the public README and licence file were read. Nothing was built or run. Statements marked [NYV] come from general knowledge and are Not Yet Verified. Project doc sites were not reachable from the cloud environment.

## What it is
A framework for lighting protocols: DMX512 over USB, Art-Net, sACN, with universe patching between inputs and outputs, and RDM fixture discovery [NYV: README was not readable from the cloud box; description is general knowledge].

## Ideas for StageBay
- Universe model: input port, output port, universe id, merge mode (HTP/LTP). Compare with `showctl` patch and `wire.rs`.
- RDM discovery as a way to fill the equipment record (model, address, firmware) instead of typing it. Mark discovered values as "reported by device", never as verified design data.
- Clear per-port status (up, down, error) for the network health view.

## Will NOT copy
Code, plugin structure, protocol implementations. StageBay already has its own Art-Net/sACN.

## Fit with cue fields
related equipment, dependencies (patch).

## Open [NYV]
Everything above should be confirmed in OLA's documentation.
