# Readback: bench-pool-contention-competitor (8 December 2026)

Receipt `receipts/bench-pool-contention-competitor/20261208T142325Z-199156f1e366` on `origin/evidence`
(evidence commit d63fd66e, bundle `pool-contention-competitor/run-20261208T142330Z.tar.gz`, sha256
15b63e2a…77f8 verified), pin 199156f1e3662b24cdad792d885efd62893df2f1, exit 0. The bundle was rescored
with the frozen `physical.py score` at that pin (byte-identical to #2888's merged scorer and to
master's): `score.json` and `outcome.txt` reproduce the workstation's exactly. Numbers are medians or
paired means over 12 rounds; core-ms are cycles at 4.905 GHz, the counters run's uncounted effective
clock (this run has no uncounted twins). Per-arm detail is in `findings.tsv`; the post-hoc arithmetic
is `readback_posthoc.py`.

## Frozen verdict: VALID, UNREPRODUCED (H1, H2, H3 scheduled 100%)

The default's excess E (workers' summed invert `STALLS_L3_MISS`, default window against window 9):
**+406.6M [+387.1, +426.0] cycles = +82.9 [+78.9, +86.8] core-ms**, wholly above zero, so the
aggressors are scored. The counters run put the same quantity at +92.6 core-ms; window 9's invert
DRAM stall reproduces (18.8 against 19.1 core-ms), the default's a little lower (101.4 against 105.9).

| class (three paced threads at window 9) | DRAM stall over base | share of E | outcome | flags | walk's demand L3 misses per block | L2 prefetch ratio |
|---|---|---|---|---|---|---|
| default window (E, reference) | +82.9 [+78.9, +86.8] core-ms | 100% | | | 128.0 vs 18.3 KB (x7.12) | x0.788 [0.776, 0.801] (PREFETCH-LOST) |
| `+cap` capacity, 12 MiB reused | +32.1 [+31.3, +32.9] | 39% | PARTIAL | NOT-RESIDENT | 73.3 KB (x3.96) | x0.905 [0.891, 0.918] |
| `+read` cold stream, 9.3 GB/s | +11.6 [+10.4, +12.7] | 14% | PARTIAL | | 27.6 KB (x1.52) | x0.853 [0.837, 0.870] PREFETCH-LOST |
| `+write` output stream, 8.7 GB/s | +34.0 [+31.8, +36.2] | 41% | PARTIAL | | 29.6 KB (x1.63) | x0.751 [0.734, 0.769] PREFETCH-LOST |

Every aggressor reached its paced rate (realised share 1.00); active decoders stayed within 4% of
the base's 3.72 (3.56 to 3.58), so no CONCURRENCY-SHIFTED; the walk's L2 evictions (x0.991 to x0.994)
and offcore data reads (x1.038 to x1.046) stayed within 5%, so no L2-POLLUTED. `+cap`'s own LLC
misses were 46% of the line bytes it touched: its 12 MiB set did not stay resident beside nine
workers, so it was partly a cold read stream too. No single class reaches half of E.

## Post-hoc reading (one run; leads, not verdicts; none of these comparisons was frozen)

1. **Two signatures, and the default carries both.** The default's walk shows a large rise in
   demand L3 misses (x7.1) and lost prefetch coverage (x0.79). Capacity reproduces the first in kind
   (x4.0) but keeps its prefetches (x0.905, just above the 0.90 bar); the write stream reproduces the
   second fully (x0.75, more than the default) but barely raises demand misses (x1.6). The cold read
   stream does a little of both. Stall per extra demand-miss KB per block: capacity 2.9M cycles, the
   default 3.7M, cold read 6.1M, output stream 14.7M. So the streams cost through latency and lost
   prefetch on few extra misses; capacity costs through many more misses, which is the default's
   dominant shape.
2. **Bandwidth alone does not make the default's stall.** Memory-controller traffic over the
   decode (rate over the cell's wall): base 6.2 GB/s, `+cap` 16.5, `+read` 15.8, `+write` 23.2, the
   default 26.3. `+write` came within 12% of the default's total rate with 41% of its stall, so
   the default's excess is not explained by DRAM bandwidth pressure; it needs the miss count.
3. **Capacity pressure alone sends the output to DRAM.** The `+cap` aggressor only reads, yet
   controller writes rose from 0.169 to 0.845 GB, 82% of the default's write excess (0.995 GB). Its
   reads evict the decoders' dirty lines, so the recycled output buffers that window 9 rewrites in
   L3 are written back instead, as at the default. This supports reading the counters run's
   post-hoc item 1 (output reaching DRAM at the default) as a consequence of L3 occupancy, not of
   the output stream's own rate.
4. **The shares nearly sum to E (39 + 14 + 41 = 94%)**, but the arms are not additive by
   construction (capacity was partly a stream, and the stream arms moved more bytes than the
   default's excess), so no decomposition of E is claimed.

## What the readback must name (owner, 8 December 09:37Z)

- **The operation:** the Open walk's demand loads missing L3 at the default's concurrency. No single
  injected kind of activity at the default's rates is enough: reused capacity raises the walk's
  misses (eviction, 39% of the stall), the streams take its prefetch coverage (output 41%, cold
  read 14%), and the default shows both at once.
- **Its cost:** E = +82.9 [+78.9, +86.8] summed core-ms of invert DRAM stall; the largest single
  class, the output stream, reproduces 34.0 core-ms (41%), capacity 32.1 (39%, flagged).
  **Milliseconds of the 16 moved: 0** (diagnostic).
- **The paired test that would price it**, as frozen for UNREPRODUCED: the combined dose, `+read`
  and `+write` together at the default's rates, at window 9, against the default. Post-hoc items 1
  and 3 say capacity belongs in that combination: the frozen combination omits the only class that
  raises the walk's demand misses in the default's proportion. The next registration should
  therefore carry `+read+write` (the frozen next test) and `+cap+write` (eviction with prefetch
  loss), frozen before data, with a capacity aggressor sized to stay resident (or its NOT-RESIDENT
  share reported as dose), on the same pin and passes. The remedy side remains lead 0's
  representation-under-contention test: a walk with a smaller reused set and fewer L2 misses at the
  default's concurrency, which now has a measured target: the capacity-shaped demand-miss rise.

## What is not claimed

An aggressor is an analogue: a PARTIAL class shows that this kind of activity at this rate raises
the walk's DRAM stall by that share, not that the extra decoders do it the same way. The test runs
in the construction-oracle cell; its carry-over to the fully real pool needs a paired run there.
Aggressor placement on SMT siblings was not controlled, only checked through L2-POLLUTED (clear).
