# `i9-kernel-bench`: fast standing cooperative copied-kernel loop on the i9

*Claim `i9-kernel-bench` (owner direction, 19 December 2026). Research tooling only: no `src/` changes, no production acceptance verdicts.*

## What it does

One standing cooperative recipe (`bench/cooperative/bench-i9-kernel-bench.json`, registered once in `bench/workstation-queue.txt` as `bench-i9-kernel-bench master expect=10m`) executes a short i9 batch (target < 10 minutes; measured **73.4 s active effort** for 10 variants across 2 kernels in 2 builds) over one or more copied-kernel harnesses (`elim-screen`, `spell-screen`, etc.):

1. **Builds** each target crate from its pinned branch/SHA in both `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`).
2. **Checks exactness** on all 233 Open Wikidata blocks (`corpora/wikidata.bz2`, SHA-256 `82f65ace...`) against the verbatim copy before timing; any mismatch aborts the batch.
3. **Times interleaved, rotated paired medians** against the verbatim copy in both builds (`rounds_per_batch = 15`).
4. **Reads per-variant hardware counters** (cycles, instructions, IPC, branch misses, Top-Down L1) via runtime PMU discovery (`research/explorations/stage-counters-i9/discover_pmu.py`, never gated by CPU model name) and `perf stat --delay=-1 --control fifo:CTL,ACK` so dump loading, warmup, and teardown are excluded.

Input dumps (`elim.dump`, `prog.dump`, `tour.dump`) are cached under `${XDG_CACHE_HOME:-~/.cache}/mibz2/kernel-bench/<corpus_sha12>/` so subsequent batches skip capture and complete in ~1–2 minutes.

## Flag: a loop result is an upper bound, not a whole-decode prediction

*Added by claim `v6-in-context`, 19 December 2026 (`docs/journal/2026-12-19-v6-in-context.md`).*

A batch times a copied loop over pre-built inputs. It does not time the code that builds those
inputs, or anything a production port adds outside the copied region. On the i9, V6 cut the
Narrow elimination loop 27-29% here. In context the loop's cut held, at −22% on the VM, but
#3724's port also added a `fill(0)` (a libc `memset` per arena node) and asserts to the arena's
construction. Those added back 85% of the saving, and 1T decode moved 0.26% in cycles.

Until a variant's construction and caller changes are timed with it, read a result here as an
upper bound on the loop's own term. Do not project whole-decode gains as kernel cut × share.
The in-context check is the stage-counter bracket recipe in
`research/explorations/v6-in-context/`: arms are production patches, and the touched regions are
bracketed by `i9/stage_patch.py`. Use it, or an equivalent that times every stage the port
touches, before projecting.

## Running a new batch (one line per variant, no new recipe or review)

1. Edit `bench/cooperative/bench-i9-kernel-bench.json`:
   - State the batch's frozen `question` and `decision_rule` before running (enforced by `validate_kernel_bench`).
   - Update `targets` (set `branch`, exact 40-hex `pin`, `crate`, and add/remove a variant — one line in `variants`).
2. Commit on `master`.
3. Signal the standing recipe under the standing queue authorisation (`frontier/OPERATIONS.md`):
   ```sh
   gh workflow run run-signal.yml -f signal=ready -f recipe=bench-i9-kernel-bench -f sha=<40-hex-master-commit>
   ```
4. Read back the archived bundle from `origin/evidence`:
   ```sh
   python3 bench/kernel_bench/score.py <bundle.tar.gz>
   ```

## Validation batch (i9-10900K vs VM)

- **Attempt:** `bench-i9-kernel-bench/20261219T125237Z-9ae0279b7282` (`pin = 9ae0279b72828267fe73b0e046a3d1eacff40168`)
- **Evidence:** `origin/evidence` commit `33faa1a9956e0a68534726176de606fed922abf7`, bundle `bench-i9-kernel-bench/20261219T125237Z-9ae0279b7282-batch-0000.tar.gz`, SHA-256 `953c447e1cb449e44fdc61366334ad2ed956591c1777342bc2a497a35965a9a1`
- **Host & PMU:** `louis-3xs` (Intel Core i9-10900K @ 3.70 GHz, kernel `6.8.0-57-generic`), `perf_event_paranoid = 0`, passes `core`, `td_l1a`, `td_l1b` (`sysfs_skl`, single active thread with idle SMT sibling).
- **Turnaround:** **73.4 s active batch effort** (1m 46s start-to-evidence including warm-cache build and publication), well under the 10-minute target.
- **Frozen question:** Do the VM copied-kernel wins on Open Narrow elimination (`A, B, V1, V3, V6` from `research/elimination-chain` @ `d06cfb99a13c`) and `hot-loop-chain-spelling` keepers (`P6, P7` vs `P0`; `T5` vs `T0` from `master` @ `6282379f327a`) transfer to the i9-10900K in both `default` and `jcc32` builds, and what do per-variant hardware counters (cycles, instructions, IPC, Top-Down L1) show on the i9?
- **Frozen decision rule:** Every variant must pass byte/state exactness on all 233 Open Wikidata blocks in both builds before timing. A variant confirms on i9 if its paired median ratio vs the verbatim baseline is `<= 0.90` in both `default` and `jcc32` builds and its cycles ratio tracks the wall gain.

### i9 vs VM paired medians (15 interleaved rotated rounds, 233 Open Wikidata blocks)

| Target / Track | Variant | VM `default` | i9 `default` (min..max) | VM `jcc32` | i9 `jcc32` (min..max) | i9 `default` cycles ratio | Frozen rule (`<= 0.90` both) |
|---|---|---:|---:|---:|---:|---:|---|
| `elim-chain` | `A` | 1.0000 (59.19 ms) | 1.0000 (25.67 ms) | 1.0000 (53.56 ms) | 1.0000 (26.17 ms) | 1.0000 | baseline |
| `elim-chain` | `B` | 0.8518 (50.28 ms) | 0.9104 (0.9004..0.9178) | 0.8905 (47.81 ms) | 0.8937 (0.8873..0.9027) | 0.9335 | miss (`default` > 0.90) |
| `elim-chain` | `V1` | 0.7304 (43.38 ms) | **0.7830** (0.7731..0.7858) | 0.7674 (41.11 ms) | **0.7683** (0.7632..0.7796) | 0.7955 | **CONFIRM** |
| `elim-chain` | `V3` | 0.6891 (41.09 ms) | **0.7154** (0.7056..0.7245) | 0.7108 (37.99 ms) | **0.7018** (0.6974..0.7131) | 0.7331 | **CONFIRM** |
| `elim-chain` | `V6` | 0.7011 (41.66 ms) | **0.7303** (0.7242..0.7437) | 0.7232 (38.65 ms) | **0.7113** (0.7069..0.7121) | 0.7394 | **CONFIRM** |
| `spell-chain` (P) | `P0` | 1.0000 (98.45 ms) | 1.0000 (42.47 ms) | 1.0000 (86.97 ms) | 1.0000 (42.24 ms) | 1.0000 | baseline |
| `spell-chain` (P) | `P6` | 0.8139 (80.10 ms) | **0.8621** (0.8553..0.8675) | 0.8570 (74.52 ms) | **0.8986** (0.8886..0.9106) | 0.8965 | **CONFIRM** |
| `spell-chain` (P) | `P7` | 0.8313 (82.07 ms) | 0.9327 (0.9239..0.9524) | 0.8776 (76.41 ms) | 0.9197 (0.9082..0.9240) | 0.9467 | miss (attenuated on i9) |
| `spell-chain` (T) | `T0` | 1.0000 (92.61 ms) | 1.0000 (40.96 ms) | 1.0000 (84.99 ms) | 1.0000 (41.27 ms) | 1.0000 | baseline |
| `spell-chain` (T) | `T5` | 0.8550 (79.16 ms) | 0.9125 (0.8894..0.9203) | 0.8831 (75.08 ms) | 0.9053 (0.8912..0.9646) | 0.9036 | miss (just above 0.90; ~9–10% gain) |

### Per-variant i9 hardware counters (`default` / `jcc32`)

#### `elim-chain` (`default`)

| Variant | Med ms | Cycles | Insns | IPC | BrMiss% | Ret% | BadSpec% | FE% | BE% |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `A` | 25.67 | 145,738,249 | 363,685,250 | 2.495 | 3.10 | 55.1 | 26.1 | 2.9 | 15.8 |
| `B` | 23.37 | 136,043,880 | 234,383,538 | 1.723 | 5.97 | 39.4 | 29.9 | 4.2 | 26.6 |
| `V1` | 20.10 | 115,940,350 | 214,399,473 | 1.849 | 7.44 | 43.7 | 35.3 | 4.3 | 16.7 |
| `V3` | 18.36 | 106,846,671 | 209,795,587 | 1.964 | 6.33 | 44.6 | 33.4 | 5.7 | 16.2 |
| `V6` | 18.75 | 107,764,092 | 212,431,898 | 1.971 | 5.63 | 46.2 | 31.6 | 5.4 | 16.7 |

#### `elim-chain` (`jcc32`)

| Variant | Med ms | Cycles | Insns | IPC | BrMiss% | Ret% | BadSpec% | FE% | BE% |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `A` | 26.17 | 148,437,672 | 388,812,968 | 2.619 | 3.09 | 58.1 | 23.0 | 3.0 | 15.9 |
| `B` | 23.39 | 136,740,076 | 235,116,336 | 1.719 | 6.01 | 39.2 | 30.2 | 4.3 | 26.3 |
| `V1` | 20.11 | 116,159,706 | 221,031,209 | 1.903 | 7.40 | 44.4 | 34.6 | 5.1 | 15.9 |
| `V3` | 18.37 | 107,407,025 | 214,139,044 | 1.994 | 6.33 | 45.5 | 33.3 | 5.0 | 16.1 |
| `V6` | 18.62 | 108,821,259 | 215,727,414 | 1.982 | 5.60 | 46.2 | 31.5 | 6.1 | 16.2 |

#### `spell-chain` (`default`)

| Track / Variant | Med ms | Cycles | Insns | IPC | BrMiss% | Ret% | BadSpec% | FE% | BE% |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| P / `P0` | 42.47 | 221,607,262 | 319,750,246 | 1.443 | 5.37 | 31.0 | 38.4 | 4.9 | 25.7 |
| P / `P6` | 36.61 | 198,680,439 | 354,408,382 | 1.784 | 6.32 | 41.5 | 30.4 | 3.2 | 24.8 |
| P / `P7` | 39.60 | 209,788,357 | 376,294,483 | 1.794 | 6.54 | 41.8 | 29.6 | 3.2 | 25.4 |
| T / `T0` | 40.96 | 218,216,714 | 447,250,635 | 2.050 | 5.42 | 48.1 | 30.1 | 3.0 | 18.9 |
| T / `T5` | 37.37 | 197,176,497 | 379,211,929 | 1.923 | 6.65 | 46.1 | 30.9 | 2.9 | 20.2 |

#### `spell-chain` (`jcc32`)

| Track / Variant | Med ms | Cycles | Insns | IPC | BrMiss% | Ret% | BadSpec% | FE% | BE% |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| P / `P0` | 42.24 | 224,953,876 | 331,849,638 | 1.475 | 5.45 | 31.5 | 39.6 | 3.7 | 25.2 |
| P / `P6` | 37.94 | 203,654,738 | 370,652,044 | 1.820 | 6.21 | 43.1 | 28.8 | 3.8 | 24.3 |
| P / `P7` | 38.84 | 207,202,128 | 380,493,433 | 1.836 | 6.21 | 42.6 | 21.3 | 2.8 | 33.3 |
| T / `T0` | 41.27 | 227,443,814 | 452,232,957 | 1.988 | 5.54 | 46.5 | 31.9 | 2.5 | 19.1 |
| T / `T5` | 37.38 | 199,249,209 | 382,687,878 | 1.921 | 6.59 | 46.4 | 29.7 | 3.0 | 20.9 |

### Key findings from the i9 counters

1. **Elimination (`V1`/`V3`/`V6`):** `B` cuts instructions by 35.6% (`363.7M -> 234.4M`) but pushes Backend Bound from `15.8% -> 26.6%` (IPC `2.495 -> 1.723`), yielding only `0.9104x` in `default`. `V1` (16-bit link loads + outlined cold `put_slow`) eliminates that backend stall (`26.6% -> 16.7%`, `-20.1M` cycles), and `V3`/`V6` (register-hoisted loop state) cut another `8–9M` cycles (`0.7154x`/`0.7303x` default, `0.7018x`/`0.7113x` jcc32), matching the VM screen within 1–3 pp.
2. **Spelling (`P6`/`P7`/`T5`):** `P6` confirms on i9 (`0.8621x` default, `0.8986x` jcc32) despite executing `+10.8%` more instructions (`354.4M` vs `319.8M`), because it cuts Bad Speculation by `8.0–10.8 pp` (`38.4% -> 30.4%` default, `39.6% -> 28.8%` jcc32) and raises IPC from `1.443 -> 1.784`. `P7` (`0.9327x`/`0.9197x`) and `T5` (`0.9125x`/`0.9053x`, cycles `0.9036x`/`0.8760x`) both remain faster than their baselines on i9, but attenuate by 4–10 pp relative to the VM screen and miss the `<= 0.90` threshold.
