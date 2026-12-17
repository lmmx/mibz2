# direct-route-wall-ledger — frozen protocol (before any timing)

Investigation `decoder-composition--direct-route-wall-ledger`, mechanism
`direct-route-busy-sys-stall-ledger`. Research only: no `src/` change on any branch that
merges, no queue row, no i9 spend, no release change.

## Question

After the deferred tour, what sets the wall of the direct contiguous route
(`placed::contiguous::budget::attempt_budget`, which `decode_parallel` takes on the i9 cell)
on Wikidata ×4: aggregate user work, kernel provisioning of the fresh demand-zero
destination, or ordering stalls (front/window/tail, candidate scan prefix, shrink suffix)?
Then: does the smallest executable removal of the provisioning term (MADV_HUGEPAGE on the
destination's 2 MiB-aligned interior, charged inside the call, with the free charged
separately) cut the call?

## Contract

- Trees: `v0.5.32` (src identical to master `75a27158`) and the #3612 Qbase port head
  `514ac11d6567bcfd052d1c0216389a8c47371017`, each with `overlay.py` applied: per-worker
  job timeline (plan / finish / take), per-thread `RUSAGE_THREAD`, phase marks, and the
  `huge` arm. `ledger::attempt` is `attempt_budget`'s body unchanged apart from marks and
  the advice.
- Input: Wikidata `wikidata.bz2` (SHA-256 `82f65ace…`, rebuilt from `bench-data`) repeated
  4× in memory = 838,800,784 decoded bytes.
- Each sample's output is checked against the sequential `mibz2::decode` (length + 64-bit
  fold); a mismatch aborts the run.
- Cells: workers ∈ {1, 4} × arm ∈ {plain, huge}; one untimed warm-up of every cell;
  10 rounds, cell order rotated and alternately reversed per round.
- Machine: this session's 4-vCPU KVM guest (THP `madvise`, defrag `madvise`). VM
  evidence is diagnostic, never an i9 claim. One host-local flock
  (`/tmp/mibz2-heavy.lock`) held for every build and the whole paired run.
- Budget: ≤ 2 trees × 4 cells × (10 + 1) = 88 attempts. No reruns of the same contract
  unless a sample errors.

## Decision rules (frozen)

Per sample, `span` = epoch join mark − allocation mark; `busy` = Σ plan + finish event
time over workers; `take` = Σ take-event time; `u = busy / (W × span)`,
`stall = take / (W × span)`.

1. **Binding at W = 4 (plain, each tree):** WORK-BOUND if median `u ≥ 0.90` and median
   `stall ≤ 0.07`; ORDER-BOUND if median `stall ≥ 0.15`; otherwise MIXED. Report prefix
   (candidates + budget + allocation) and suffix (truncate + shrink) shares of the call.
2. **Provisioning share:** MATERIAL if median `sys / (user + sys)` of the call at W = 4 plain
   is ≥ 0.10; report minor faults and the worker-side sys split.
3. **Huge arm (each tree, each W):** geometric mean of per-round `huge/plain` call ratios with
   a percentile bootstrap 95% CI (10,000 resamples, seed 3612). ADVANCE-HUGE if the W = 4 upper
   bound < 0.97 on both trees; NO-GAIN if the interval contains 1.0 or its lower bound
   exceeds 0.97; HARM if the lower bound > 1.0. Report the free (drop) time separately: it is
   delivered cost the caller pays, not hidden.
4. Qbase/.32 at matched cells is informational only (VM; the i9 readback #3604 governs).

A verdict here can at most justify a registered i9 recipe or a production candidate under
the ordinary gates; it never adopts anything.
