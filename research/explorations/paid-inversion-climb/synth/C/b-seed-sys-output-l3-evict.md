# C (climb b) seed pick `output-l3-evict`: retire finished output lines from the shared L3 (CLFLUSHOPT)

This works from seed pick A of `synth/W00/seed-seed-systems.md` (root `RawRuns->Output`, budget 335.11 ms x1,
prior memory-locality), investigation `explore--paid-inversion-climb`.

Build-free. Nothing was compiled and no corpus or capture was rebuilt. One immutable evidence bundle was read
with `git show` (no fetch, no ref change), and three Python scripts run on it and on the shared counts. Units are
x1 CPU ms over the 233 Open blocks, route 10t_direct, release 0.5.35 (whole call 352.677 ms; bar 10.58 ms). No
body here has a wall time. Evidence classes are marked MEASURED (read from a recorded run), PRICED (counts times
stated prices) or UNKNOWN (an assumption with its range). The cache model is UNKNOWN by class: it screens
mechanisms and measures nothing.

**Status: complete. Two candidates: E1 (candidate) and E2 (STOP bound for the traffic-neutral class).**

## 0. Pick, root, holds

The pick is EvictOutput: after Finish's 32 KiB CRC tile pass, one CLFLUSHOPT per finished 64 B output line.
The i9-10900K has CLFLUSHOPT but no CLWB or CLDEMOTE. The seed's decisive datum was "IMC B/B readback on the
current direct x4 call". That datum already exists in the record (section 2).

Holds (`map/live.md`):
- E1 edits `src/open/out_tail_tour/program.rs` (`Program::emit`) and the copy paths of `Buffer::finish` in
  `src/placed/contiguous.rs`. `program.rs` is listed by `hot-loop-chain-spelling-production`, which is open and
  unheld, and by the `open-build-once` idea card. A handoff must say it edits `program.rs`.
- E1 draws on neither Pass 1, nor the run records, nor `ret_start`, and builds no second producer of them.
- #3940 (program-retained-ranks, head 3e28f5db) changes the scratch of MTF to Pass 1, and so the per-worker
  footprint W. Its effect on E1 is priced as a sensitivity on W (section 3).

## 1. Prior records (what exists, what was never run)

- L194 worker-resident-decode (pin 4e8c3977, 10 workers, consumer none), MEASURED:
  - IMC base (whole-output destination) 4.456 B/B against lent 1.105 B/B.
  - CPU 1458 against 1039 ms x4 (sys 305 against 21; user difference about 135 ms x4, 34 ms x1).
  - Faults 219,237 against 7,779.
  - The whole-output destination costs about 2.06 B/B beyond the output's own 1.29 B/B.
- `research/composition-probes/shared-cache-residual`:
  - Hypothesis H, verbatim: "the finished output ... evicts each worker's construction scratch, which the next
    block then fetches again".
  - It was not supported by the callgrind model (one worker, 2.38 B/B < 3).
  - "eviction arms are not run". No eviction arm exists anywhere.
- `pool-contention-competitor` / `pool-contention-combined` (stream route):
  - The write-allocate output stream alone is 41% of the contention effect E; with cap6 it reaches 90.6%
    (super-additive).
  - The recommended next test included "reduced-L3-occupancy output emission". It was never done.
- `output-write-allocate`, L254: STOP for non-temporal tiles. NT stores to fresh, kernel-zeroed lines write twice.
  CLFLUSHOPT does not: it writes the spelled line back once, and the zero is never written separately.
- Hold `decoder-composition--direct-output-residency` (mechanism `retire-finished-output-from-shared-cache`):
  - Claimed 62934f40c9 and released 076192f7fd after one hour.
  - No outputs, directory or dead-ends row.
- `frontier/deltas/2026-12-23-epoch-edge-scratch-ownership.md`: "MTF to chase cost 490 M more cycles on the
  direct route than on the stream route ... unexplained".
- `frontier/deltas/2026-11-26-worker-l3-footprint.md` (older code): per-worker live set 0.845-0.897 MiB, peak
  1.352 MiB, Scratch high-water mark 1.492 MiB.
- No prior CLFLUSHOPT, CLWB or cache-retirement measurement anywhere in the repository (grep).

## 2. The decisive datum: in-situ memory traffic of the 0.5.35 call (MEASURED)

Bundle `origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz` (sha256 6239a09c...50fed8):
- i9-10900K, kernel 6.8.0-57, sources de62367f, commit 4ec4a8a9d54f, input `corpora/wikidata.bz2` (sha
  82f65ace) x4.
- `ft_probe insitu 10` brackets exactly one fresh `mibz2::decode_parallel` call with the perf control fifo
  (`research/explorations/contended-first-touch/ft_probe.rs:389-404`).
- `uncore_imc` data_reads and data_writes, `perf stat -a`.
- The scorer crashed on these rows, so they were never reported. `scripts/l3evict_imc.py` reads them.

| cell | reads B/B | writes B/B | total B/B | GB/s | window ms |
|---|---:|---:|---:|---:|---:|
| insitu-10 (3 reps) | 1.801 / 1.827 / 1.803 | 2.313 / 2.311 / 2.318 | 4.114 / 4.138 / 4.121 | 25.45 / 25.50 / 25.36 | 135.6-136.3 |
| insitu-8 (3 reps) | 2.27 / 2.22 / 2.27 | 2.33 / 2.32 / 2.34 | 4.60 / 4.53 / 4.61 | 20.1-20.3 | 189-190 |
| insitu-10-drop (free of the result) | 0.05-0.06 | 0.01-0.02 | 0.06-0.08 | 2.2-2.4 | 23-30 |

The call runs at 75.1% of the highest whole-machine rate the same bundle saw (33.9 GB/s).

Floor and induced traffic, per output byte:
- Floor 1.407 B/B: the same bundle's fresh-page micro (W=10, shared, 204,777 pages) gives 1.061 KiB read and
  4.115 KiB written a 4 KiB page, and the compressed input (47,419,732 B x4) is read twice (scan and Huffman).
- Induced 2.709 B/B (65.7% of traffic): 1,282 KB read and 1,156 KB written per block (932 blocks x4). That is
  4.67 M read lines and 4.21 M written lines x1, about one 1.2 MB per-worker scratch evicted and fetched again
  each block.
- Core PMU of the same cell, median of reps, ms x1 at 4.90 GHz:
  - store-buffer-full 27.4 (8.0%)
  - STALLS_MEM_ANY 79.0 (23.2%)
  - STALLS_L1D_MISS 48.6
  - store-walk active 3.96
  - kernel 59.2 of 329.4

## 3. Shared-L3 occupancy model (UNKNOWN class; screening only)

Model (`scripts/l3evict_sim.py`), all sizes scaled 1/8:
- A 16-way set-associative L3 at 1/8 scale (2,560 sets = 20.97 MB).
- Ten workers, each doing Plan(i) then Finish(i-10):
  - input 50,880 B
  - scratch W, reused every block
  - a pooled page tape of 285 KB (2m + dictionary) written at Plan and read at Finish
  - 900 KB of zero-filled, never-reread output
- With EvictOutput, each finished tile except its newest line is flushed after its CRC, and the rest at the end
  of the block.

Policies:
- LRU, SRRIP, BRRIP, DRRIP.
- The Skylake-family L3 policy measured by Abel and Reineke (nanoBench; uops.info/cache.html: Skylake, Kaby Lake,
  Coffee Lake; Comet Lake is that generation but not listed): QLRU_H11_M1_R0_U0 in dedicated sets, with
  followers switching to a variant that "occasionally inserts new blocks with age 3".
- QLRU-A models that structure, QLRU-T is the variant everywhere at 1/16, and QLRU-T15 is a Haswell-like 15/16
  extreme.

`scripts/l3evict_price.py` interpolates, for each policy, the W at which the shipped arm reproduces the measured
1,282 KB/block of induced reads, and reads the flush arm at that W:

| policy | calibrated W | shipped induced R/W KB/block | EvictOutput R/W | removed | W consistent with footprint (live 886-941 KB, HWM 1,564 KB) |
|---|---:|---:|---:|---:|---|
| LRU | 998 KB | 1,282 / 1,131 | 225 / 204 | 82.2% | yes |
| QLRU (dedicated) | 1,000 KB | 1,282 / 1,130 | 164 / 152 | 86.9% | yes |
| QLRU-A (documented structure) | 1,081 KB | 1,282 / 1,135 | 209 / 190 | 83.5% | yes |
| QLRU-T | 1,082 KB | 1,282 / 1,135 | 209 / 189 | 83.5% | yes |
| SRRIP | 1,456 KB | 1,282 / 1,075 | 399 / 291 | 70.7% | yes (near HWM) |
| BRRIP, DRRIP, QLRU-T15 | > 2,400 KB | never reach 1,282 for W <= 2.4 MB | - | ~1% at 2.4 MB | **no** |

How this reads:
- Scan-resistant policies cannot produce the measured traffic with the measured footprint. At W = 1.6 MB they
  make at most 313-375 KB/block.
- L194's lent arm shows directly that taking the output stream out of the L3 removes about 2 B/B on the i9.
- The documented QLRU family, calibrated, lands at W = 1.00-1.08 MB, which is 6-22% above the measured live set.
- The model is therefore read in the QLRU family: EvictOutput removes 83.5% (82-87%) of the induced
  scratch/tape traffic.
- W sensitivity (QLRU-A sweep): the removed bytes per block rise from 2,018 KB at W 1.08 MB to 2,391 KB at
  1.4 MB, then fall to 2,023 KB at 1.6 MB and to 786 KB at 2.0 MB, where the cliff is the scratch itself. So a
  #3940 or held-out footprint up to about 1.6 MB keeps or raises the benefit, and above 2 MB kills it.

## 4. Candidates

### E1 `evict-output-paced-clflushopt` (new operation EvictOutput; new representation RetiredOutput)

**Signature.**
- `EvictOutput : (Output[block b, lines below align_down(at)], CRC folded) -> RetiredOutput`, value identity
  `RetiredOutput == Output`, under root RawRuns->Output.
- Inside Finish: `Program::emit` and the settled-CRC, literal and RLE copy paths of `Buffer::finish`.
- No shipped stage is replaced. The body adds work to spell+check and is credited against the construction
  stages whose scratch the output displaces: mtf, pass1, induction (arena+eliminate+seal), wiring, chase.

**Mechanism.** Every byte of output is written once and never read again in the call. On the i9's inclusive,
QLRU-family 20 MiB L3, such a stream is inserted like reused data, so it displaces the ten workers' scratch:
- Without the body, the reuse distance of a scratch line is D = 10W + 9 MB output + 0.5 MB input + 2.9 MB tapes,
  about 22.4 MB at W = 1.0 MB, which is over 20.97 MB.
- Retiring each line once its tile CRC is folded leaves about 0.6 MB of output in flight, so D falls to about
  14 MB.

Body, in `emit`, with three state words: `flushed` (line offset), `limit` (`align_down(at)` after each tile CRC)
and the feature bit in `Kernels`:
- After each spelled tape page (about 2,021 B of output = 31.6 lines), flush up to 32 lines in
  `[flushed, limit)`. Pacing matches production, so no 512-line burst saturates the 12 fill buffers. A burst
  would risk about 3.2 us a tile, 20.5 ms x1.
- At the end of the block, flush to `align_down(d)`. The first and last partial lines of the block's range are
  never flushed, because the neighbouring blocks may share them.
- Fallback: without CLFLUSHOPT the code is the shipped code.

**Exactness and safety.**
- CLFLUSHOPT has no architectural effect on memory values (Intel SDM: write back if modified, then invalidate).
  It is ordered after older writes to the same line, and every flushed line is below `at`, which is final and
  already in the CRC.
- Vector overshoot writes only at or above `d`, which is above `limit`.
- The value path (spell, RLE1, CRC, malformed-input returns) is byte-identical.
- No Lean law is needed, because no value changes.
- Memory safety: one `unsafe` intrinsic under `#[target_feature(enable = "clflushopt")]` on pointers inside the
  block's own subslice, with boundary lines excluded so that no line shared with another worker is touched.
  This needs B5 review.

**Counts x1.**

| unit | count |
|---|---:|
| lines (n/64) | 3,276,526 (block-boundary partial lines add at most 233) |
| tiles | 6,400-6,633 |
| demand-zero pages | 51,196 |
| tape pages | 103,780 |
| blocks | 233 |

Held-out regime: flush cost per output byte is identical. Its tapes are 1.77x larger per output byte (m/n
0.2247), about +0.18 MB per worker, which moves the operating point to about 1.26 MB, inside the
benefit-rising range. That figure is UNKNOWN: there is no held-out IMC.

**Charged cost** (`l3evict_price.py`, floor / realistic / pessimistic, ms x1):

| item | floor | realistic | pessimistic | class |
|---|---:|---:|---:|---|
| CLFLUSHOPT per finished line (0.2 / 1.0 / 3.0 ns) | 0.655 | 3.277 | 9.830 | UNKNOWN |
| pacing test per spelled tape page (1 ns, predictable) | 0.104 | 0.104 | 0.104 | PRICED |
| tile-end branch, one mispredict per tile (3.65 ns) | 0.024 | 0.024 | 0.024 | PRICED |
| demand-zero fault (locked ops in the handler order outstanding flushes; 0 / 10 / 50 ns a fault) | 0 | 0.512 | 2.560 | UNKNOWN |
| Finish's mutex waits for the block's last flushes (100 ns a block) | 0.023 | 0.023 | 0.023 | PRICED |
| feature test (once a call, cached) | 0 | 0 | 0 | PRICED |
| **total** | **0.81** | **3.94** | **12.54** | |

Not charged in-call (stated):
- About 20.97 MB of output that the shipped call leaves in L3 at return is written back inside the call
  (+0.025 B/B, included in the traffic below).
- The caller's first read of the last output loses those L3 hits. That cost falls outside the call.
- RLE1, CRC, first touch and stores are unchanged.
- No allocation.

**Recovered construction time.** The bound is the route excess: direct minus stream stage counters
(`research/cost-map/results/i9-prices.json`, 0.5.33, ms x4) for mtf 7.37, pass1 15.85, induction 23.96, wiring
33.83 and chase 22.83, giving 25.96 ms x1. L194's base-lent user CPU, about 24 ms x1, agrees independently.

| | attribution | removed | recovered |
|---|---:|---:|---:|
| ceiling | 1.0 | 1.0 | 25.96 |
| central | 0.674 (wiring excluded as a route confound: 17.50 / 25.96) | 0.835 (QLRU-A) | 14.61 |
| low | 0.5 | 0.707 (SRRIP) | 9.18 |

**Saving (ms x1).**

| case | saving |
|---|---:|
| ceiling | **25.15** (25.96 - 0.81) |
| realistic | **10.67** (14.61 - 3.94; the bar is 10.58) |
| low | -3.36 |
| high | 21.75 (QLRU 0.869, attribution 1) |

The upside from lower DRAM queueing in spell+check (about 58 ms of byte-proportional memory time; store-buffer
stalls 27.4 ms) is UNKNOWN and not credited.

**Traffic after the body** (B/B):

| case | B/B | minimum wall at 33.9 GB/s |
|---|---:|---:|
| shipped | 4.121 | 102.0 ms |
| realistic (L194's lent residual of 0.99 B/B kept, 83.5% of the rest removed) | 2.707 | 67.0 ms |
| optimistic | 1.787 | 44.2 ms |

Both are below the 3.39 B/B that 10 GB/s needs (E2).

**Prices on #3940 (3e28f5db).** The flush costs are identical, because the output is unchanged. The recovered
term follows #3940's W (section 3 sensitivity) and is UNKNOWN until measured. The body does not touch MTF or
Pass 1.

**Novelty.** New operation EvictOutput and new representation RetiredOutput (`synth/types.md`). It is new to the
record: no CLFLUSHOPT and no eviction arm was ever run, and the residency hold was released without outputs. The
fact that makes it pay is that the output is write-once inside the call while the L3 is LRU-like (QLRU family).
Retiring the output at its producer turns about 1.2 MB a block of scratch refetch into L3 hits, and charges only
one non-blocking instruction a line on data that must be written back anyway.

**Uncertainty and plausibility.**
- Uncertainty 0.7: the flush price, the attribution and the policy are each UNKNOWN.
- Plausibility 0.30 that the net is at least the bar. Of that, about 0.8 is LRU-like policy, 0.6 is a flush at
  most 1.5 ns, and 0.65 is attribution.

**Verdict: candidate.** The ceiling clears the bar 2.4 times and the central estimate sits on it. E1 is also the
only body from this seed that lowers the traffic floor which E2 shows every 10 GB/s composition must lower.

### E2 `dram-wall-traffic-neutral` (STOP bound; not a body)

**Statement (PRICED from MEASURED inputs).**
- The 0.5.35 direct x4 call moves 4.121 B/B (median, range 4.114-4.138) at 25.45 GB/s, 75.1% of the 33.9 GB/s
  ceiling.
- Any body or composition that leaves traffic per output byte at that level cannot finish in less than
  4.121 x 838.8 MB / 33.9 GB/s = 102.0 ms wall, so at most 8.23 GB/s.
- 10 GB/s (83.88 ms) needs at most 3.39 B/B at 100% of the ceiling, and at most 2.88 B/B at 85% sustained.
- So every 10 GB/s composition must remove at least 0.73 B/B (realistically 1.24 B/B) of DRAM traffic.
- Traffic-neutral CPU work can win at most 33.9 ms wall (102.0 vs 135.9), and only 16-23 ms at 85-90% sustained
  use.
- Fewer workers do not help: 8 threads move 4.53-4.61 B/B.

Of the 4.12 B/B, the floor is 1.41 and the induced remainder 2.71 (65.7%). The remainder is what can be cut.

**What the map's conclusion missed.** The map places the remaining gap in "front, construction compute and
output memory behaviour" and prices visit removals in CPU time. It does not use the whole-machine bandwidth
already in use, so it cannot see that construction-compute bodies, alone or composed, hit a DRAM wall before
10 GB/s. Output memory behaviour, or any other traffic cut of at least 0.73 B/B, is a necessary component and
not one option among three.

**Robustness.** The bound fails only if the i9 can sustain more than 41.2 GB/s (4.121 x 10 GB/s) of this mix,
which is 44% writes. That would be 88% of dual-channel DDR4-2933's 46.9 GB/s theoretical. The DIMM speed is not
in `machine.txt` (UNKNOWN); 41.2 GB/s would be 80% even of DDR4-3200.

**Verdict: stop**, for the class of bodies whose traffic stays above 3.39 B/B (2.88 at 85%).

## 5. Witnesses

Run from the repository root. Python 3 with numpy and nothing else; `git show` is read-only.

1. `python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/l3evict_imc.py` writes
   `scripts/out/l3evict_imc.json`.
   - Input: `origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz`, checked against sha256
     6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8.
   - Key numbers: insitu-10 4.114 / 4.138 / 4.121 B/B, 25.36-25.50 GB/s; floor 1.407; induced 2.709 B/B = 1,282.2
     read + 1,155.8 written KB/block; store-buffer-full 27.40 ms x1; bound 102.0 ms, 8.23 GB/s, 3.39 / 2.88
     B/B.
2. `python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/l3evict_sim.py` writes
   `out/l3evict_sim.json` (LRU, SRRIP, BRRIP, DRRIP; about 7 min).
   `python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/l3evict_sim.py --policies QLRU,QLRU-T,QLRU-A,QLRU-T15 --tag qlru`
   writes `out/l3evict_sim-qlru.json` (about 7 min). Seeds are fixed (1, 8), so the output is deterministic.
   Key rows: QLRU W 1000 KB shipped 1,281.6 / 1,129.7, evict 163.3 / 151.7. QLRU-A W 1000 KB 1,126.7 / 999.3
   against 147.0 / 135.2.
3. `python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/l3evict_price.py` writes
   `out/l3evict_price.json`.
   - Inputs: 1 and 2, and `synth/tools.py` (T.N, T.BAR_MS).
   - Key numbers: calibrations as in section 3; cost 0.81 / 3.94 / 12.54; recovered 25.96 / 14.61 / 9.18;
     saving ceiling 25.15, realistic 10.67, low -3.36, high 21.75; traffic 4.121 -> 2.707 (1.787).

## 6. Verdicts and next actions

- **E1 candidate.**
  - Next action: one i9 build-and-measure handoff through the principal, with both arms in one build.
  - Add the paced CLFLUSHOPT to `Program::emit` and the `Buffer::finish` copy paths behind a cargo feature. The
    handoff must name `program.rs`, which the open `hot-loop-chain-spelling-production` lists.
  - Run `research/explorations/contended-first-touch/ft_run.py` (imc and count phases, insitu-10, 3 reps) for
    IMC B/B and call time, plus the cost-map stage counters for mtf..chase and spell.
  - Kill if IMC stays above 3.39 B/B, or if the construction stages fall by less than 10.58 ms x1 plus the
    measured spell+check increase.
  - Raise if IMC is at most 2.9 B/B with the stages down at least 10.58 net.
  - A cheaper pre-step needs a build, which is outside this role: a VM micro of the paced CLFLUSHOPT price in a
    spell-like store stream. The VM has clflushopt. It prices issue cost only, not residency, because the VM's
    L3 differs.
- **E2 stop** for the traffic-neutral class. Composition rule: every 10 GB/s composition must carry at least
  0.73 B/B (realistically 1.24 B/B) of measured DRAM traffic reduction on the in-situ IMC readback. The
  `ft_run.py` imc phase is the measuring instrument; its scorer must be fixed to report insitu rows.
