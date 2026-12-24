claim: par-fused-lowt-breadth
by: claude-code
outcome: partial
evidence: par-fused-lowt-i9/run-20261220T120850Z.tar.gz at origin/evidence 10e99628, sha256 5abf7cf7fa719d86c1977d938fdc882c64b5222b5ef04dd784b82d5913f756b0 (recomputed); bench/release-scaling 0.5.35 (i9); research/composition-probes/par-fused-lowt/vm/transfer-0535.jsonl (VM)

**What was asked:** decide whether the low-thread evidence for #3910 still holds on the 0.5.35 kernels, and whether the promotion meets PERFORMANCE-POLICY and C6.

**What I found:**
- The old run's `src/` is identical to v0.5.34. The readback delta says both arms share the 0.5.35 kernels. That is wrong at 1-3 threads: the stream decoder's workers there are not lazy and do not run Open. The error is on the safe side, since only `par_fused` gained.
- At 4 threads both arms gained. Bounding the old ratios by the i9's own stream decoder gain (0.906 at pinned 4) keeps pinned 1-4 and unpinned 2-3 below 1. It does not keep unpinned 4 and 6 below 1 on Wikidata x4. The working is in `research/composition-probes/par-fused-lowt/README.md` section 6.
- PERFORMANCE-POLICY 2c allows older evidence only while its performance inputs still apply. They do for the bounded placements and not for the rest.
- C6: the 20 December registration was frozen and reviewed (6429794152) before data, and this admits a subset of its passing placements. An ordinary merge under the policy needs no new registration.
- CPU, which the readback delta reported for Wikidata only: `text` uses more CPU in some admitted cells (`inmem`, `default`: pinned 4 threads 1.348 [1.119, 1.624], unpinned 3 threads 1.361 [1.190, 1.557]) for 10 to 13% less wall. That is acceptable under 2d.

**What changed in #3910:**
- Unpinned 4-7 threads go back to the stream decoder (`PAR_FUSED_SPARE_TO_THREADS = 3`). Pinned 1-5 and unpinned 2-3 stay promoted.
- The red `rust` job was `miri_deferred_tour_on_a_checked_in_stream` comparing a process-wide counter that other tests also raise. Its single worker is the test's own thread, so it now reads a per-thread count. Test-only code; no assertion is weaker.
- The ledger row was added, which was the red `ledger` job.
- New run card `par-fused-lowt-0535-queue` for the repeat, with the use of each outcome fixed before data.

**What's next:**
1. Green CI at the new head, then one independent review of the dispatch change and the transfer argument, then merge.
2. After the merge and once `contended-first-touch-queue` releases the queue file, open and take `par-fused-lowt-0535-queue` (status `idea` now: the board is over `max_open_claims`).

**Caveats:** the VM has four cores without SMT and its intervals are wide. Pinned 5 threads is interpolated. Machines with 1-5 single-thread cores and as many threads asked now take the pool as well; only the VM has measured that class. #3402 would speed up the stream decoder at 2-3 threads if it lands, which shrinks this gain without reversing it on its own figures (0.88 and 0.85). `CHANGELOG.md` is untouched because `contiguous-large-output` holds it, so the release entry is still owed.
**Incidents:** none
**Utility:** 3 | ships the part of the low-thread promotion the evidence supports and sends the rest to one 25-minute run.
