# Pulse: cross-swarm custody is an unnecessary global barrier

30 November 2026. Owner-requested investigation of the failure of pulse generation 5 to open while an independent ordinary reswarm was running.

## Observation

The pulse run `20261130T093757Z-ab2ffa` completed four generations and all 32 siblings were archived by 17:10 UTC. Its immutable run bound is 45 charged attempts, with recruitment ending at 21:07 UTC. The remaining 13 attempts are not an entitlement to launches.

The workstation barrier initially waited for the segmented-scratch experiment and then for the updated v0.5.23 physical release preflight, `bench-release-preflight@c0e9725a41b21c9982ea11db3c4758e169eb370b`. Both returned. At the 19:03 UTC [frontier status](https://github.com/lmmx/mibz2/issues/943), the preflight bundle was present at `origin/evidence` `0cabfed8` but not yet dispositioned. Arrival satisfies the exact-pin workstation barrier; it does not establish a release PASS. The queue sensor reported all 53 ready entries had evidence.

The custodian reported that generation 5 was then inhibited solely by the independent reswarm `20261130T181812Z-4a145d`, which began at 18:18 UTC with 40 peers, 5 retired and 35 unarchived at that snapshot. The earlier ordinary swarm `9e64c2` had been reported stopped but had briefly still appeared in the barrier output. The cause of that earlier discrepancy is not established. The custodian's contemporaneous report, supplied by the owner at about 19:10 UTC, was:

> The v0.5.23 preflight has returned from the i9, so the workstation side is clear. The only blocker left is the other reswarm, `4a145d`. It's large: 40 peers started, 35 still unarchived. Re-arming.
>
> The v0.5.23 regression run on the i9 has returned, so the workstation queue is clear: every queued entry has its evidence back.
>
> Generation 5 is now blocked only by another custodian's reswarm, `4a145d`. It started 40 peers at 18:18Z, and 35 are still unarchived. At that pace it's unlikely to finish before recruitment closes at 21:07Z.
>
> If it doesn't, the pulse stops after 4 generations: 32 siblings, all archived, 13 of 45 launch attempts unused. I'll record that on the run record and stop.
>
> The next check is at 19:10Z.

The forecast is the custodian's, not an observed final outcome. The generated status showed 27 live reservations across the repository (not a count of active sessions). The earlier capacity increase in #1841 set the ordinary swarm target and live-hold limit to 40. That increased the potential duration of an unrelated custody obstruction; it did not introduce the obstruction.

## Cause: two distinct barriers conflated

Read the source at [d3178a34](https://github.com/lmmx/mibz2/blob/d3178a341f623b653ce03fc09e7ec5d9dff05848/frontier/tools/swarm.py#L1033-L1087).

`pulse_open` checks the requesting custodian's own fresh counts of unarchived, unhanded and uncertain sessions, all of which must be zero. It then constructs:

```python
others = [
    f"{r[2].get('mode')} run {r[0]} is {r[2].get('state')}"
    for r in runs()
    if r[0] != tag and r[2].get("state") != "stopped"
]
blocked += [f"prior custody unfinished: {o}" for o in others]
```

The [read-only `pulse_barrier`](https://github.com/lmmx/mibz2/blob/d3178a341f623b653ce03fc09e7ec5d9dff05848/frontier/tools/swarm.py#L1173-L1200) duplicates the same predicate and returns nonzero if any other run is unfinished. Neither predicate tests whether that run belongs to the requesting custodian, uses a relevant dependency, exhausts a shared resource, or creates an integration obstruction. The [Pulse protocol](https://github.com/lmmx/mibz2/blob/d3178a341f623b653ce03fc09e7ec5d9dff05848/frontier/SWARM.md) explicitly describes the global rule; `tests/test_swarm.py::PulseTests::test_round_one_only_after_prior_custody` enforces it. This is not simply a stale-status bug. It is the intended current policy producing an unwanted coupling.

Let (u_i,h_i,q_i) denote the requesting custodian's own unarchived, unhanded and uncertain counts; let (W) be the exact-pin workstation-clear predicate; let (R_j) be the state of another run. Omitting other existing gates for clarity, the current opening predicate contains

```text
(u_i = h_i = q_i = 0) AND W AND (for every j != i, R_j = stopped).
```

A non-stopped state of any unrelated run vetoes opening, even if all other conditions are satisfied. Increasing its population can extend this wait. The global conjunct measures lifecycle state, not actual competition for a resource. A long ordinary reswarm therefore serialises an independent pulse against unrelated housekeeping. This can produce lost research time and unused attempts, without establishing a safety benefit in the observed case.

This is separate from the single recruiting-run pointer: only one flux or pulse may be unfinished under the existing pointer/ledger rule. The proposed change concerns coexistence with independent finite ordinary swarm or reswarm batches, not allowing multiple flux/pulse runs.

## Proposed repair: local custody, shared material constraints

Retain the pulse's synchronised generational semantics. Every session owned by the requesting custodian (including any earlier batch it created) must be safely archived or otherwise satisfy the existing retirement rule; all contributions must be integrated or durably handed off; no uncertainty about its own custody is permitted. This is a local dependency, not a global lock. Do not use another custodian's reported counts as proof of one's own custody.

Keep shared constraints genuinely shared: atomic hold/ownership exclusion, configured live-hold capacity, applicable admission headroom and independently takeable work supply (including pending arrivals where the existing mechanism requires them), integration/recovery pressure, quiet/drain, exact-pin workstation barrier, spending/harness ceilings, immutable per-run bounds and charge-before-create. A real shared obstruction or a missing observation required to establish safety still inhibits opening or admission. Do not assume that 35 unarchived sessions are 35 holds, or that an unrelated run's unknown state by itself establishes a resource shortage. If existing admission information cannot safely establish headroom under concurrent launches, identify the missing observation and fail closed on that particular dependency; do not simply replace the blanket lock with an equally categorical new lock or invent permission.

The run-local generational barrier is distinct from shared recruitment policy. Its read-only projection and authoritative opening transition should use the same decision logic, and report other runs separately as observations, with explicit causal reasons for any actual inhibition. The existing one-claim/one-hold semantics remain binding and no other custodian's run, sessions or reservations may be stopped, archived, reassigned or changed by this repair.

This is an application of [sensate backpressure](../../frontier/sensate-backpressure.md): pressure arises from evidenced obstructions or capacity, rather than the identity or mere existence of another collectivity. A global barrier is appropriate for an actually shared dependency, such as the physical workstation evidence condition under the present pulse design. Unrelated custody is not such a dependency merely because both runs use the repository.

## Falsification and scope

Use an isolated fixture with two custodians, a pulse whose own generation is completely retired and handed off, and a separately authorised ordinary reswarm with an active run record. With a clear exact-pin queue and known admissible shared capacity/supply, the next pulse generation must open once; the other run stays active and unchanged. Replay the 32-of-45 generation-four case. The same fixture with actual exhaustion/congestion, relevant unknown observations, own unfinished custody, outstanding workstation evidence, quiet/drain, expired cutoff, pointer mismatch or exhausted attempts must refuse under the appropriate existing gate. Test duplicate/racing open and charge operations, stale records, and agreement of read-only barrier reporting with the shared component of opening. The existing prior-custody test must be amended by explicit meaning: keep prior custody belonging to the same custodian binding, replace the unrelated-run veto. No production sessions, new launches or workstation time are needed to establish the fixture.

The repair must not restart or extend the current pulse, alter its 45 attempts or deadline, or force a stopped record merely to clear the barrier. If it lands too late for that run, a future explicitly authorised pulse benefits. This is a proposed change, not an implemented or tested remedy.

Owner direction in this conversation: “Write all this up and entry it in journal and then make a new work task to resolve it”. The repair is registered separately as [pulse-run-local-custody-barrier](../../frontier/claims/pulse-run-local-custody-barrier.toml). This direction does not authorise any change to spending, custody safety, physical evidence requirements or substantive integration gates.
