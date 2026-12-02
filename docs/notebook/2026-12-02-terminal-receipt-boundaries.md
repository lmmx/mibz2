# Native completion evidence and stopped-run boundaries

Consolidation of `pulse-durable-terminal-receipts`, 2 December 2026.
Source baseline: `e52cb3e7` (full master history, independent single-branch clone).
No controller implementation or historical run changes.

## Bounded question and check

Before executing checks: determine whether the existing final-receipt path can
preserve a native observation through audit failure, and whether a saved Git
assertion can establish post-reconnect non-reactivation in the available runtime.
Budget: source inspection plus the existing focused terminal-preservation and
unattributed-ownership tests, once each. No native peer launches, retirements,
reactivations or live fixture refs. This is contract analysis, not new acceptance.

## Native evidence boundary

The available hosted collaboration tool contract describes `list_agents` as a
live status inventory and `followup_task` as able to trigger a turn when idle.
It exposes no durable completion event, lifecycle generation, history of
reactivation, or atomic retire-and-attest operation. A read-only inventory call
succeeded in this session; it is evidence of API availability only. No terminal
observation or retirement was performed or inferred. Private handles and the
inventory are intentionally not copied into this record.

A persisted assertion can bind a reported observation to a run, attempt and clone.
It cannot establish that no follow-up occurred later. Two histories can leave the
same Git assertion: the peer remained terminal, or was reactivated after that
assertion. An unavailable native inventory cannot distinguish those histories.
Therefore Git attribution alone cannot qualify the second history as safe.

The supported next implementation can persist partial evidence before fallible
audits, then require a fresh independently observed completion plus the existing
preservation/ownership checks to finalise it. A saved observation is usable only
with separately established continued validity and non-reactivation. The present
API inventory alone does not supply that guarantee. This is a scoped capability
limitation, not a ban on the documented finite-swarm terminal-retirement procedure.

## Existing controller boundary

`pulse_retire` in `frontier/tools/swarm.py` checks the native-verification assertion,
private key/clone binding, `depart`, remote evidence reachability and release of
ownership before its sole `_pulse_write`. An audit failure writes no partial
observation. `_terminal_peers` validates completed `evidence`/`retired_at` pairs;
it has no partial-observation lifecycle.

There are two independent stopped-state guards. `pulse_retire` refuses stopped
runs. `_recovery_lineage` refuses any successor whose parent was stopped and
checks administrative-closure outstanding/retired counts against its ledger.
Removing only the first guard would create a lineage that recovery rejects.
Overwriting the old closure counts would erase the distinction between what was
known at closure and what was learned later. The next design must preserve that
distinction without reopening recruitment, refunding charges or extending bounds.
This record authorises no new stopped-run mutation or receipt route.

## Validation

Both focused existing regressions passed (2/2, 5.598 seconds):

```sh
python3 tests/test_swarm.py \
  PulseTests.test_terminal_custody_requires_preservation_and_recovered_capacity \
  PulseTests.test_terminal_retirement_refuses_unattributed_live_legacy_ownership
```

They establish the existing
intact-controller behaviour only; they do not simulate native reactivation history
or qualify saved observations after reconnect. The frozen claim test and done_when
are retained byte-for-byte.
