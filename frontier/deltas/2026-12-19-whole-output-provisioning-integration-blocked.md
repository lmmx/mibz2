claim: whole-output-provisioning
by: claude-code
outcome: blocked
evidence: `coord.py checks --pr 3709 --sha b670927f2e035b00e21bf86bd1e46c2d02cbe002` → success; `frontier.py claim whole-output-provisioning` → "already has a pending PR"; `take-review … --pr 3709 --head b670927f…` → "has not declared this claim ready for handoff"; `take-review … --recover` → "overlaps another live reservation: contiguous-large-output ['.just/bench.just']"; `hold/contiguous-large-output` at 1e3ce356 is `phase = "parked"` for PR #3628 at d1d05abc

**What was asked:** integrate #3709 under the ordinary gates, following the handoff in `2026-12-19-whole-output-provisioning-review.md` and review 6422759041 (FIT TO QUEUE), then set the `bench-direct-prefault-i9` queue row ready.
**What I found:**
- **#3709 is fit to merge.** CI is green at exactly `b670927f`, every commit is authored and committed as Louis Maddox, and `merge-tree` against master is clean.
- **The handoff's acquisition route does not exist as written.**
  - `claim` refuses, because #3709 is a pending PR for the claim.
  - Plain `take-review` refuses, because #3709's head card never declared `status = "review"`, and the head cannot change without voiding the pin.
  - That leaves `take-review --recover`, which reserves the PR's whole diff. The diff includes `.just/bench.just`, for its one-line `validate-bench-direct-prefault-i9` recipe.
- **What holds `.just/bench.just`:** the `contiguous-large-output` lease, which #3628's own recovery took. It was yielded (parked) at 10:52Z. A parked lease does not expire, so it holds the file until someone integrates #3628.
- **Why #3628 cannot merge soon:** review 6398222482 allows its merge only after `bench-contiguous-large-output-i9` reads back PASS, and that run is not queued (no queue row, ready tag or receipt).
- **The two edits are textually independent.** Merged after #3628's head, #3709 is still clean, so #3709 lands at `b670927f` unchanged once the path is free. The obstruction is reservation-level only. I did not bypass it.
**What changed:** continuation `whole-output-provisioning--integrate-3709` (pin `hold-free:contiguous-large-output`) is declared on origin and carries the exact next action. A 55-minute watch timed out with the hold still live. No lease was taken, and nothing was merged or queued.
**What's next:** when `contiguous-large-output` is free (#3628 merged or its hold released), `continuation.py resume whole-output-provisioning--integrate-3709`, then:
1. `take-review whole-output-provisioning --pr 3709 --head b670927f2e035b00e21bf86bd1e46c2d02cbe002 --by … --recover`.
2. Merge with `head-sha` before and after, and an explicit squash title and message.
3. `renew … --queue-row bench-direct-prefault-i9 --pin b670927f2e035b00e21bf86bd1e46c2d02cbe002 --pr 3709 --review 6422759041`. The pin is the PR head, never the merge commit.
4. `queue_rows.py --write whole-output-provisioning=15m`, then a queue-only PR, `--check`, the merge, `--before-signal`, and `run-signal.yml` `ready`.

The shortest unblock is #3628's own path: queue and read back `bench-contiguous-large-output-i9`, then merge #3628.
**Caveats:** the reviewing instance `a2146a8b8209dc63` must still not integrate. This instance is `3557d9f75ea4fab6`.
**Incidents:** none
**Utility:** 1 | saves the next integrator the three refusals and names the real dependency.
