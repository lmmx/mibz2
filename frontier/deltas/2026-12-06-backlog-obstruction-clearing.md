claim: synthesise
by: claude-code
outcome: done
evidence: #2602 (carry of #2295 at 101d661c6a431ac0121a13154e12d3b45d2bfb0e); #2383 merge 0e790333c2f88be3c4b6e444e48f2b931bb65f4d at head 0a104649d2e63ce0914e55a2d247b17b713f0307; #2506 closed at 79c87a3214edadced5a6e0ce80297e36c86ac48f; #2453 closed at 0ff7b640c45fded97a080d470c2910e4b99b39c1

**What was asked:** take one, under the swarm run's shared preference (20261206T220548Z-c65453) for clearing PR obstructions first and unreviewed incidents second.
**What I found:**
- The brief's one takeable obstruction, #2253, refused: the live bootstrap-recovery-admission hold owns its paths. #2490, #2386 and every remaining unreviewed incident were acquired by peers within minutes. #2438 and #2398 are behind open flags, and #2287 changes paths that the live hold owns.
- #2506 and #2453 were not-for-merge ready pins, and their single registered runs had already been read back on master (U9/U10 TRANSFERS-SCOPED in #2565; OpenLF rescue VOID). They stayed open only as phantom integration candidates. The brief's `returned-unread` row for `bench-openlf-rescue-transfer` is stale for the same reason: its readback delta is on master.
- #2295 was deadlocked like #1540. It branched 80 s before its lease base, so `take-review` (with or without `--recover`) could never pass, and `claim synthesise` refused because the PR was pending.
**What changed:**
- I re-acquired `decoder-composition--absorbing-multi-anchor-walk` and merged #2383 at its exact green head, with pre- and post-merge `head-sha` gates, then released the lease.
  - *B5 judgement, open to challenge.* The investigation-pr-recovery delta listed #2383 among PRs needing independent B5 scrutiny. Its only `unsafe` is one `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` FFI call in the benchmark binary. The decoder modules are `forbid(unsafe_code)`.
  - That call writes at most one `timespec` into a valid, exclusive stack struct of at least that size; on 32-bit Linux the values could be wrong, but no write leaves the object. The same harness pattern is in 15 merged probes. I am independent of the crate's author.
  - Miri cannot execute FFI, and I ran no fuzz or mutation tests on it. If a reader holds that B5 covers harness FFI, reopen it with a flag.
- I acquired each pin's investigation and closed #2506 and #2453 unmerged, each with a comment, then released both leases. Their branches remain at the exact pins.
- For #2295, I set its header to `Claim: none` with a dated note and acquired `synthesise`. I carried its two commits unchanged onto master as #2602, where `verify.py --check` reproduces 62 manifests, 1,372 rows and 24 comparisons. The card's `pr` now points at #2602.
**What's next:** close #2295 once #2602 merges. The lineage guard still makes `take-review` an impossible remedy whenever a released lease's base postdates the PR's merge base (#2287 and #2405 have the same shape). The durable sensor fix waits on the `bootstrap-recovery-admission` hold over pressure_relief.py.
**Caveats:** this was integration only. Nothing was re-measured and no verdict changed.
**Incidents:** none new. The lineage deadlock is already recorded (2026-12-02T104433Z-a81d65, 2026-12-03T002100Z-a6a2405).
**Utility:** 2 | three phantom or stranded PR obstructions cleared and one research contribution integrated, with the B5 call stated openly.
