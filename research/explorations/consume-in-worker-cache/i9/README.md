# bench-consume-in-worker-cache-i9: the frozen i9 rule (unqueued draft)

*Never queued: the claim was dropped into `worker-resident-decode` (#3679) after the VM stage,
and the just wiring was removed. Kept as a reusable skeleton; run it directly with
`bash research/explorations/consume-in-worker-cache/i9/run.sh` if ever needed.*

Claim `consume-in-worker-cache` (owner direction, 18 December 2026; rule R6). Research only: the
recipe decides whether each consumer's route survives at the i9's 7–10 worker regime, never a
production change.

## What runs

The VM harness unchanged ([`../harness`](../harness), [`../hook.patch`](../hook.patch) on base
`2e84279f5e9a5a49127277e3f813238f97199195`), built twice (default; JCC-32B
`-C llvm-args=-x86-branches-within-32B-boundaries`):

1. Exactness at 1 and 10 threads on Wikidata x4 (838,800,784 B) and text x4 (268,435,456 B):
   decoded bytes of both routes and each consumer's deliverable on every arm against libbzip2's
   output under the sequential reference consumer. Any mismatch voids the run.
2. Timing: 1, 4, 7 and 10 threads (unpinned, the shipped plan for each; at 10 threads
   `decode_parallel` takes the direct contiguous route). The streaming arms (`lent`, `cb0`,
   `cb`) use `StreamDecoder::new`, which under the i9's facts simulated on the VM
   (`with_machine(Machine::service_target())`) is the trimmed lazy workers at 10 threads, whose
   `worker` loop carries the hook ([`../results/simulated-i9-10t.txt`](../results/simulated-i9-10t.txt):
   not the service core; `lent` and `cb` exact for all three consumers). Should it ever be the
   service core, whose teams finish blocks outside the hooked loop, the harness falls back to lazy
   workers 8/32 and logs it. Consumers: hash (CRC-32C), newline index
   and JSON structural tokeniser, arms `dp`, `dp+seq`, `dp+par`, `lent`, `cb0`, `cb`, 10 rounds
   with the arm order rotated each round after one unrecorded warm-up of each arm. The harness
   asserts that every block's part came from the hook, so a route that bypassed it voids the run.
3. Informational, if `perf stat -a` may count `uncore_imc`: memory-controller read and write
   bytes per output byte for `dp+par` and `cb`, hash, 7 and 10 threads, 5 rounds each.

Expected duration about 25 minutes (`expect=30m`).

## Rule (frozen before queueing)

Per consumer, from `summarise.py` (median walls; baseline = the faster of `dp+seq` and `dp+par`):

- **KEEP** if `cb / baseline < 0.915` on Wikidata x4 at 10 threads in **both** builds, and no cell
  (either corpus, any thread count, either build) has `cb / baseline > 1.085`.
- Otherwise **KILL** that consumer alone (a `frontier/dead-ends.tsv` row); the claim continues
  with any that are kept.

`score.py` applies it and writes `outcome.txt`.

## Predictions (frozen with this rule)

The i9 column of [`../PREDICTION.md`](../PREDICTION.md), frozen before the VM stage and not
re-tuned on its results: cb/baseline at 10 threads 0.80 (hash), 0.80 (newline index), 0.88
(tokeniser), from #3661 c1's projector figures (DRAM 3.36 -> 0.89 B per output byte at 10 workers,
1.86 -> 0.07 at 7; page faults gone). Memory-controller bytes per output byte (hash, if countable):
`dp+par` about 3, `cb` under 1 at 10 threads.

What could make the i9 smaller than the VM: the VM's whole output is faulted in 4 KiB pages
(transparent huge pages `madvise`), so `decode_parallel`'s destination there costs ~205k minor
faults and ~0.43 s of system CPU per Wikidata x4 decode; the i9's direct contiguous route
provisions and first-touches differently. `thp.txt` and the `minflt`/`sys_ms` columns record it.
