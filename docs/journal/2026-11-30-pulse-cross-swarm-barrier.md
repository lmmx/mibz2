# Pulse generation barriers and independent swarm custody

30 November 2026. Operational diagnosis and proposed correction; no change to the admission mechanism has yet been made.

## Observation

The pulse run `20261130T093757Z-ab2ffa` reached the barrier after generation 4: 32 attempts, 32 siblings started, 32 safely archived. Its original attempt ceiling was 45 and its recruitment cutoff was 21:07 UTC. The increased limits authorised later that day did not extend that run.

At first the next generation waited for exact-pin workstation evidence, including `bench-segmented-scratch` and `bench-release-preflight` at candidate `c0e9725a41b21c9982ea11db3c4758e169eb370b`. The custodian reported that both had returned, that the repository's workstation barrier was clear, and that the remaining obstruction was another custodian's reswarm `20261130T181812Z-4a145d`: 40 started, 5 retired, 35 unarchived. An earlier report also described `9e64c2` as stopped but still reported by the barrier; that transient discrepancy has not been independently reproduced. The 19:03:29 UTC [frontier status](https://github.com/lmmx/mibz2/issues/943) agreed with the 40/5 population and the pulse's completed fourth generation; its release section reported the preflight bundle returned unread. Evidence arrival is not evidence of a passing release gate. The physical runner's current state is unknown.

The owner's question was: “Hm it seems due to the multi swarm lock?” The subsequent direction was to record the diagnosis and register work to resolve it.

## Source-level cause

Source inspected at [fc2df91c](https://github.com/lmmx/mibz2/commit/fc2df91cd84b8a0c5a0959b2dbc25272d421e510), independently of the custodian's interpretation.

- [`pulse_open`, lines 1033–1118](https://github.com/lmmx/mibz2/blob/fc2df91cd84b8a0c5a0959b2dbc25272d421e510/frontier/tools/swarm.py#L1033-L1118): first checks the run's pointer, limits, cutoff, phase, generation number and fresh native observations; then adds every other run whose state is not `stopped` to the obstruction list.
- [`pulse_barrier`, lines 1173–1200](https://github.com/lmmx/mibz2/blob/fc2df91cd84b8a0c5a0959b2dbc25272d421e510/frontier/tools/swarm.py#L1173-L1200): repeats this predicate independently and returns a nonzero status for any such run.
- [`runs`, lines 308–319](https://github.com/lmmx/mibz2/blob/fc2df91cd84b8a0c5a0959b2dbc25272d421e510/frontier/tools/swarm.py#L308-L319): enumerates the shared run records, not just the calling custodian's own records.
- [Pulse protocol](https://github.com/lmmx/mibz2/blob/fc2df91cd84b8a0c5a0959b2dbc25272d421e510/frontier/SWARM.md#pulse-synchronised-generations-clocked-by-workstation-evidence) explicitly requires that “no other run record is unfinished (prior custody)”. The existing test `test_round_one_only_after_prior_custody` enforces the categorical exclusion. This is therefore a defect in the current design under concurrent independent swarms, not an accidental divergence from its documented rule.
- The separate flux/pulse recruiting pointer, CAS acquisition, and one-unfinished-recruiting-run exclusion are not the same mechanism. They must remain intact.

Let P be the pulse run, U(P), H(P), Q(P) the fresh counts of its custodian's unarchived, unhanded and uncertain sessions, S the fresh distinct eligible supply, and W the exact-pin workstation ledger predicate. Let R be the shared run records. The current generation-opening guard includes

```
U(P) = H(P) = Q(P) = 0
S is known and positive
W = clear
for every r in R other than P: state(r) = stopped
```

in addition to the existing gates. The final conjunct imposes a repository-wide lifecycle barrier. It does not test whether an unrelated batch consumes the resources needed for a legitimate pulse admission. Even when the first three conditions hold, a new ordinary reswarm is sufficient to inhibit the pulse. Repeated independent launches may keep the predicate false until its fixed recruitment deadline; unused charged-attempt allowance is not a reason to extend that deadline.

## Proposed correction

The generational barrier should be local to the pulse's custody and dependencies. Custody already is an obligation of the launcher, not an authority over other participants. A custodian must account for every session it created, including relevant older batches, and must preserve or hand off work before release and archive. An unrelated active custodian does not acquire jurisdiction over the pulse merely by having unfinished housekeeping.

Distinguish three classes:

1. Local custody and lineage: preserve the pulse's own departure/handoff/uncertainty checks, the calling custodian's older outstanding custody and its native harness constraints. Do not infer that another run belongs to a different custodian solely from a tag or mode; distinguish ownership reliably or fail closed when it matters.
2. Shared material constraints: actual reservation and admission capacity, pending arrivals, distinct takeable work, verified integration and recovery pressure, actual provider ceilings, exact-pin workstation evidence and existing spending bounds. A live external swarm may affect these conditions, but its existence is not itself evidence that they are exhausted. Reuse existing atomic acquisition and sensate-flow machinery; do not equate a reservation with a session, an archive with useful work, or absent telemetry with zero occupancy. Charge shared/intermediate demand only once.
3. Exclusive recruiting authority: retain the single flux/pulse pointer, immutable per-run bounds and cutoff, CAS attempt accounting, no retry/refill outside existing authorisation, quiet/drain, no cancellation or force-stop of another batch, and existing refusal handling.

The intended rule is not that two swarms may always recruit simultaneously. It is that an unrelated ordinary swarm's run state is descriptive, not a categorical inhibition, when fresh evidence establishes a permitted independent admission under the actual shared constraints. A same-custodian prior batch, unknown relevant ownership/capacity, contested work, incomplete local preservation, or a genuine shared resource dependency still inhibits admission. An external swarm may remain active while the pulse advances only if these conditions are satisfied. No separate scheduler or permanent coordinating role is implied.

This is an instance of [sensate backpressure](../../frontier/sensate-backpressure.md): an observed constraint should explain its own inhibition and expose a legitimate relief action when one exists. The present boolean global predicate instead ties completion of otherwise independent run lifecycles together. The remedy is to narrow the scope of the barrier and retain real dependencies, not to raise limits, extend the cutoff, mark another run stopped, or archive sessions prematurely.

## Falsification

Before implementation, reproduce the observed shape in a hermetic bare-remote fixture: generation 4 complete, 32/32 archived, exact-pin queue clear, spare useful work and residual budget, independent ordinary reswarm 40 started/5 retired. The old guard must refuse because of that run alone. Construct a paired case with equivalent real capacity but the unrelated run stopped; it should not change the legitimate admission decision under the new rule.

Verify countercases: own custody incomplete, ownership or relevant capacity unknown, a second unfinished recruiting run, exhausted or contested supply, admission races, pending arrivals, blocked integration or unavailable exact-pin evidence, stale/unknown run observations, deadline, quiet/drain, refusal and stale or duplicated wakeups. Retain the first-generation prior-custody regression for the same custodian; change only the incorrectly global scope of that test's expectation. The reporting and enforcing paths must use the same projection and not disagree about blockers at an identical snapshot. Verify that ordinary swarm and asynchronous flux retain their semantics. No live sessions are required to demonstrate the fix.

The implementation and independent review belong to the separate [pulse-local-custody-barrier](../../frontier/claims/pulse-local-custody-barrier.toml) claim. This entry neither opens generation 5 nor authorises additional spending. The pulse's original deadline remains binding.
