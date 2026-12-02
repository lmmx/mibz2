# Administrative closure of the 1 December swarm

2 December 2026, 15:56 UTC — explicit owner direction to clean up the unresolved 1 December swarm.

The ordinary finite swarm `20261201T183807Z-54164e` was hard-stopped on 1 December after reported shared-devbox CPU oversubscription. Its original custody deadline was 20:38:07 UTC on 1 December. The authoritative record remained in `draining` after the deadline.

Under the finite-run deadline closure described in [SWARM.md](../../frontier/SWARM.md), the owner has directed administrative closure of this exact expired run. The remote recording operator is not its original custodian and cannot access its native inventory or clone preservation checks. This is an owner-directed record-only disposition, not an ordinary custodian attestation, a change to the custody protocol, or a general cross-custodian closure mechanism.

- Previous exact run head: [060682a2](https://github.com/lmmx/mibz2/commit/060682a2cb3bb8234da7e5f80943fe27305bd989).
- New exact run head: [b149cf1e](https://github.com/lmmx/mibz2/commit/b149cf1e90ec48065be289fb25236ed136b49ee5).
- [Authoritative run record](https://github.com/lmmx/mibz2/blob/swarm/run/20261201T183807Z-54164e/run.json): `draining → stopped`, with original deadline, custodian, and historical counts preserved.
- Update was a non-forced fast-forward, guarded by the previous exact run head; readback verified stopped state and unchanged archival counts.
- Last recorded starts: 40; native archives: 0; physical retirements: 0; verified terminal retirements: 0; unresolved exceptions: 40. These are historical recorded counts, not a current native population observation.
- Current native state, preservation and outstanding custody are unknown. The previous record reports PR #2006 merged and its lease released; no broader completion inference is made.

No holds were released, no peers were killed or archived, no clones or history were deleted, no counts were fabricated and no other swarm, registry, configuration, rule, deadline or admission limit was changed. This closes the expired finite run's administrative lifecycle; it does not clear its custodian's unresolved exceptions, establish recovered headroom, or grant recruitment authority. Any subsequent custody evidence remains attributable to this original run.

The owner's 1 December hard stop and prohibition on further substantive work or recruitment for this run remain binding. No replacement run or additional task is implied by this receipt.
