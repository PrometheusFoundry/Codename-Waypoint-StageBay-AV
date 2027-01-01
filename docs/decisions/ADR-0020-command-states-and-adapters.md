# ADR-0020: Command states and adapters

- Status: PROPOSED. Docs only; no code in this slice.
- Date: 2027-01-01. Slice 1 of the show control and simulation plan.

## Context
`showctl` sends commands through several paths: OSC, Art-Net and sACN
(`wire.rs`, `dmx.rs`), HTTP and OSC orders for Resolume and SMODE
(`servers/`), and a `Simulation` server that records what it was sent
(`servers/sim.rs`). Each path reports in its own way, and none says how far a
command got. The Live view (`live.rs`) has `RowState` for a cue row
(Todo, Next, Running, Over, Done, Skipped, Section). That describes where the
show is, not what happened on the wire. "Done" can therefore mean "we wrote a
packet", which on a live show is not the same as "the device did it".

## Decision
1. **One `CommandState` enum**, shared by every path:

   | State | Meaning | Who sets it |
   |---|---|---|
   | Planned | In the cue list, not yet due | cue list |
   | Ready | Due next; target adapter is connected and armed | engine |
   | Triggered | A GO, hotkey or clock asked for it | engine |
   | Sent | Bytes left StageBay (socket accepted them) | adapter |
   | Acknowledged | The device replied in a way that proves it acted | adapter |
   | Failed | Refused, timed out, adapter offline or disarmed, with a reason | adapter |
   | Unknown | Lost track (adapter dropped after Sent, feedback contradicts) | adapter |

2. **Sent is never shown as done.** Only Acknowledged counts as confirmed.
   Protocols with no reply stay at Sent for good: Art-Net and sACN output,
   fire-and-forget OSC. They are labelled "Sent, unconfirmed", never
   "confirmed". A protocol may reach Acknowledged only where a reply exists
   (HTTP status from Resolume or SMODE, OSC reply, or feedback read back),
   and each adapter documents which reply it accepts.
3. **Transitions are one way** (Planned, Ready, Triggered, Sent, then
   Acknowledged or Failed). Unknown can follow Sent or Acknowledged. A retry
   is a new command with its own record, not a rewrite of the old one.
4. **Adapter trait** (name and exact signatures decided in slice 2):
   - `capabilities`: what the adapter can do and whether it can ever
     acknowledge (`can_acknowledge: bool`).
   - `config`: host, port, universe and similar, as data.
   - `connection`: Disconnected, Connecting, Connected, Error, as seen by the
     adapter. Never "connected" from configuration alone, the same rule as
     ADR-0019 for NDI sources.
   - `last_error`: text of the last failure, or none.
   - `send(command)`: returns the state reached and a reason when Failed.
   No adapter reads a clock; time comes in as an argument, so tests are
   deterministic.
5. **Existing paths are wrapped, not rewritten**: OSC, Art-Net/sACN `Wire`,
   Resolume, SMODE, and `Simulation`. Slice 1 changes no behaviour. The
   `Simulation` adapter is the default for dry runs and records every command
   with the state it would have reached; its Acknowledged is always
   "simulated" and labelled so.
6. **Naming.** `Cue.armed` already means "this cue is enabled" in the cue list.
   The global switch planned for slice 3 is called **Output enabled** (off at
   every start), not "armed", to avoid two meanings of one word. Disabled
   output makes every adapter return Failed with reason "output disabled"; it
   never silently drops a command.
7. **No invention.** A command with no target adapter, or an adapter with no
   reply channel asked to acknowledge, stays at its honest state. Nothing is
   filled in to look complete.

## What this does not decide
- Where the ledger is stored and the migration number (slice 2: check the
  next free number at build time).
- The UI column and wording (slice 2).
- Timecode, MIDI, device driver files (slices 4 and 7).
- Anything in `showplayer`; it is out of scope for this ADR and untouched.

## Acceptance for the slices that follow
- Unit tests with synthetic data for each transition, including "Sent with no
  reply stays Sent", "adapter offline gives Failed with reason", and
  "Simulation never reaches a real socket".
- A cue run on `Simulation` produces a ledger with no state above Sent except
  those the simulated reply rules allow.
- Real-device behaviour is NOT RUN until a PC test with gear.

## Risks
- Reply semantics differ per protocol; a wrong "Acknowledged" on a live show is
  worse than none. Each adapter's ack rule gets its own test and a note here.
- Two state enums (`RowState`, `CommandState`) must not merge; the row
  reports show position, the command reports wire outcome.
