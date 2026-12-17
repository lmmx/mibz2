# What sets the direct route's wall after the deferred tour

Investigation `decoder-composition--direct-route-wall-ledger` (mechanism
`direct-route-busy-sys-stall-ledger`). Research only: no `src/` change merges, no queue row,
no i9 spend, no release change. Protocol frozen at `8c4701ca` before any timing; addenda A
and B frozen at `af5f2d29` and `fefd46d8`, each before its own timing ([PROTOCOL.md](PROTOCOL.md)).

## Answer

On this session's 4-vCPU KVM guest, the direct contiguous route that `decode_parallel`
takes on the i9 cell is **set by aggregate work, not by ordering**. Workers were busy
99.4% of the epoch at four workers on both trees. Waiting in the pool's `take()` (front,
window and tail together) was 0.2%, and the last worker finished within about 1 ms of
the first. The parallel candidate scan before the epoch was 2.9% of call CPU. Nothing
here would let reordering, overlapping or earlier placement buy wall time. Only removing
work can.

The work divides as follows for the Qbase port (#3612 head `514ac11d`), four workers,
Wikidata ×4 (838,800,784 B), addendum B medians, call CPU = user + sys = 1,711 ms:

| Term | CPU ms | Share | Where |
|---|---:|---:|---|
| Inversion + RLE1 plan / Qbase program | 669 | 39% | `plan` after MTF |
| Kernel provisioning of the fresh destination | 306 | 18% | `finish` sys, 204.8k minor faults |
| Spelling + tile CRC + stores | 287 | 17% | `finish` user |
| Huffman item read | 192 | 11% | `plan` |
| MTF / RLE2 front | 173 | 10% | `plan` |
| Candidate scan | ~49 | 3% | before the epoch, all workers |
| Pool waits (`take`) | 4 | 0.2% | |

Shipped 0.5.32 (= master `src`) differs as expected for the deferred tour. Its spelling
sits in `plan` (remainder 907 ms, 52%) and `finish` is almost all kernel (sys 401 ms,
user 57 ms, 26% together). The contiguous copy runs into lines the fault has just zeroed.

**Provisioning is material (frozen rule 2: MATERIAL on both trees).** Kernel time is 20%
(Qbase) and 25% (0.5.32) of call CPU at four workers. Nearly all of it is the
destination's first-touch faults inside `finish`: 204.8k of about 210k faults. Plan-side
kernel time is about 22 ms.

**Huge pages do not clear the frozen bar (rule 3 at W = 4: NO-GAIN).** The arm advises
`MADV_HUGEPAGE` on the 2 MiB-aligned interior of the demand-zero destination. Huge/plain
call ratios were 0.931 [0.902, 0.960] on 0.5.32 and 0.969 [0.954, 0.986] on Qbase. The
rule needed both upper bounds below 0.97. At one worker both passed (0.912, 0.927), so
the frozen W = 1 line reads ADVANCE-HUGE, but the primary contract is multi-worker. Faults
fall 33×. Kernel time falls only to 245 and 282 ms, so most of the provisioning is page
zeroing, not fault overhead. Zeroing remains for any fresh anonymous output under the
`&[u8] -> Vec<u8>` contract. The arm also cuts the caller's drop of the returned vector
from about 27 ms of single-threaded `munmap` to 2 ms. Call plus drop gives 0.879
[0.853, 0.905] (0.5.32) and 0.914 [0.901, 0.929] (Qbase). The drop is delivered cost
outside the benchmark's API timer, not hidden.

## What this means for 10 GB/s (derived, not measured on the i9)

The i9 readback #3604 staged Qbase at 146.76 ms. That run measured process CPU but not
user/sys or pool waits. If the i9 matched the VM's u ≈ 0.99, wall ≈ work / 10, and 84 ms
needs about 43% less aggregate work. Applying the VM shares to 146.76 ms gives
inversion/program ~57 ms, provisioning ~26 ms, spelling ~25 ms, Huffman ~16 ms, MTF
~15 ms and candidates ~4 ms. The VM probably overstates faults, because nested paging
makes them dearer, so the bare-metal provisioning share is the largest transfer unknown.

- **The scan/placement critical-path lead is falsified at four workers.** At ten it is
  bounded by the tail (about one block, ~1.5 ms) plus the candidate prefix, roughly 2% of
  the call. An i9 ledger showing u < 0.95 would revive it.
- **The provisioning floor is page zeroing.** Fault overhead beyond zeroing was 3%
  (Qbase) to 11% (0.5.32) of call CPU here. Removing the zeroing needs a destination that
  is not fresh: a caller-owned or reused buffer, which changes the public contract.
  That is an owner API matter (`needs_louis` parallel-decoder-pool) and does not count
  toward the defined target.
- **Eliminating intermediate output after the tour cannot by itself buy much.** Qbase's
  finish-side spelling is 17%, and an earlier i9 arm (Qearly: direct spelling plus early
  publication) showed no call gain over Qbase. The remaining large term is construction:
  inversion and the program are 39%. Leads that avoid building links (paired-gap,
  contraction) are aimed at the right term. Together with Huffman + MTF (21%), they hold
  most of the 43% that must go.

## Reproduce

```sh
# corpus: bench/wikidata.py build from origin/bench-data windows (SHA-256 82f65ace…)
git worktree add wt-32 v0.5.32; git worktree add wt-qb 514ac11d6567bcfd052d1c0216389a8c47371017
for t in wt-32 wt-qb; do
  python3 overlay.py $t && cp driver.rs $t/examples/ledger.rs   # run 1
  # addendum A: python3 overlay_plan.py $t ; addendum B: python3 overlay_finish.py $t
  (cd $t && cargo build --release --example ledger)
done
wt-32/target/release/examples/ledger wikidata.bz2 4 10 1,4 plain,huge > run1-v032.jsonl
python3 -I analyze.py v032=results/run1-v032.jsonl.gz qbase=results/run1-qbase.jsonl.gz
```

Raw rows are in `results/*.jsonl.gz`. Every sample's output matched the sequential
decode (838,800,784 B, fold `a863161270fb45a5`). Scores: `results/run{1,A,B}-score.txt`. Since
addendum A, `analyze.py` prints extra zero columns for earlier runs; the verdict lines replay
unchanged. Measured addendum A perturbation at four workers: Qbase +2.9% call median
against run 1 (440.1 vs 427.7 ms), 0.5.32 +0.3%.

| Run | Attempts | Cells |
|---|---:|---|
| 1 | 88 | both trees × W {1, 4} × {plain, huge}, 10 rounds + warm-up |
| A | 28 | both trees × W {1, 4} × plain, 6 rounds + warm-up |
| B | 10 | both trees × W 4 × plain, 4 rounds + warm-up |

## Next

1. An i9 ledger of the integrated 0.5.33 route (user/sys, minor faults, pool waits) would
   settle the provisioning share and u at ten threads. This record registers no recipe.
   0.5.33's campaign owns the queue.
2. A huge-page destination is a candidate only together with its drop saving, and only
   with THP defrag risk measured on the i9. #3478 found KVM defrag variance and `mremap`
   EFAULT hazards on the old growth path. The direct route allocates once and shrinks
   once, which avoids those growth hazards.
3. Construction avoidance against inversion and program (39%) is the largest lever left
   on the target contract.
