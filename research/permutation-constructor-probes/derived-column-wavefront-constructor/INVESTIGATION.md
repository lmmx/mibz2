# Investigation: a run-space wavefront constructor for the derived column

Append-only record for `permutation-constructor-golf--derived-column-wavefront-constructor`
(mechanism `derived-column-fband-wavefront-constructor`). Registration frozen at
`e652738444eafdfeb5b76d8053c7fe060e459686` ([`registration.md`](registration.md), SHA-256
`664d0cc3b959cf027186e7565ad191d7362ebb33f8cbcb0da004d60b949cf5f3`) before any Wikidata census
or timing.

## Pins and environment

- Base: `origin/master` `b0f25f8c543cd4aae4b435812d11d9f49e2ecf2c`.
- Crate: copy of `research/permutation-constructor-probes/derived-column-rle-constructor/` at the
  base pin (`v4d`, `v4e`, Open control, harness unchanged) plus `src/wave.rs` (the arm),
  `exact5`, `phases5`, `bench5` in `src/main.rs`; `AnchorGeom::{anchor_of, row_of_anchor}` and
  `word_table_intern` made `pub(crate)`; one `wave` field in `ConstructScratch`.
  `#![forbid(unsafe_code)]`; `cargo fmt --check` and `cargo clippy --release -- -D warnings` clean.
- Corpus: `wikidata.bz2` rebuilt from `origin/bench-data` windows via `bench/wikidata.py`,
  SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; 233 admitted
  primary blocks, held-out = last 116 (`104,398,845` B), train = first 117.
- Local machine: 4-vCPU KVM container, Intel Xeon @ 2.10 GHz (AVX2, 2 MiB L2/core),
  `rustc 1.99.1`. Not the i9. Local timings are descriptive only (registration, Stage 2).

## Stage 1: exactness (registered gate) — PASS

`exact5` (`data/exact5_baseline.txt`): `w5` declines exactly when `v4e` does; otherwise decode
byte-identical to `walk`, with `off_run` and band count identical to `v4e`, on 15/15 routing
fixtures, 14/14 synthetic suite, guards (`guard_runs` 8/8 declined, `guard_random` 8/8 declined,
`guard_text` 8/8 exact), 117/117 train and 116/116 held-out Wikidata blocks. Re-run after every
implementation change below (same result each time).

## Census (held-out, 116 blocks; `data/census_heldout.tsv`)

| quantity | `w5` | #2561 / earlier receipts | difference, accounted |
|---|---:|---:|---|
| seeds | 7,508,698 | `r − 1` summed: 7,508,577 | +121: the touching cuts `l3, r3, orig_ptr, orig_ptr+1` that are not already L-run starts |
| step-0 hits | 46,468 | 46,468 | 0 |
| step-0 deaths (width-1 extinction) | 5,842,297 | 5,842,295 | +2 (cut seeds on F-band cuts) |
| `Λ⁻¹` moves | 13,561,102 | 13,561,070 | +32 (chases from cut seeds) |
| later hits | 694,817 | 694,815 | +2 |
| touch stops | 119 | — | chases that reach a gap touching `A` (that gap is its own seed) |
| boundaries (anchor indices, incl. `orig_ptr` cuts) | 741,396 | — | — |
| bands spelled | 741,512 | `v4d` surviving bands 741,512 | 0 |
| bands after `push_piece` merging | 741,399 | `r_D` = 741,399 (`v4e` 741,399) | 0 |
| spelling steps, unshared | 34,522,238 | `C_word` 34,522,200 | +38 |
| spelling steps, fused | 24,333,706 walked + 10,188,532 reused | "23.59M fused residual" | see below |
| distinct words / dictionary bytes | 422,682 / 22,113,560 (+ 8 B spans) | `v4d` `distinct_V` 422,682, `dict_B` 25,498,728 | 0 (`22,113,560 + 8 × 422,682`) |

(The first `exact5` run, `data/impl1/exact5_baseline.txt`, predates the cut-seed deduplication and shows
seeds 7,509,041 and moves 13,565,165: duplicated chases from cuts that were also L-run starts.)

Fused spelling: a run whose left boundary is a hit at depth `h ≥ 1` takes the `h` chase bytes as
the last `h` letters of its word and resumes the LF walk at the chase's seed row `τ` (the
backward walk of the run's first anchor reaches `τ` after exactly `h` steps, and no row in
between is an anchor, because the chase stops at touching gaps). Reused bytes = 10,188,532;
walked = 24,333,706; sum = the unshared 34,522,238 exactly. #2561's 23.59M is the same quantity
counted over its own seed set.

## Implementation engineering (train split only; held-out reserved)

Changes to the arm's implementation, same registered mechanism (phases 1–5 unchanged), each
checked by `exact5` and compared with `phases5` (best of 5 passes, 117 train blocks, alternating
binaries in one shell because this VM drifts by ±25% between passes):

1. **impl1** (directory over 64-row chunks + forward scan): `C ≈ 833 ms` on train (wavefront
   198, spelling+interning 534, tables 54). The one held-out local `bench5` run of impl1
   (`data/impl1/`, both builds, all four cells VOID, control spread 1.78–1.83) is kept as
   descriptive data: `w5` 935–1001 ms `C+E` against `v4d` 337–405 and Open 153–154.
2. **Rank bitmaps**: L-run and F-band starts as bitmaps with per-64-row rank bases; LF and `Λ⁻¹`
   become `y + off[rank(y) − 1]`, branchless. `C ≈ 348` (wavefront 77, spelling 189, tables 40).
3. **Fused spelling, back-pointer log** (BFS rounds logging `(parent, byte)`): spelling steps
   −29% but slower overall — reconstructing each suffix serially through scattered log entries
   costs what it saves.
4. **Fused spelling, depth-first chase lanes** (step 0 as one pass over the sorted seeds; the
   1.6M survivors chased depth-first in 8 interleaved lanes, hitting chases' bytes copied
   contiguously): spelling ~141–158 vs ~190–210 unfused in the same process.
5. **Settle-by-mask spelling lanes** (step all 8 lanes, then settle the rare finished lanes):
   kept. The same treatment of the chase lanes was slower (stops are frequent: mean chase
   ~7.6 steps) and was removed. 16 lanes: slower than 8.
6. **Packed records**: rank word and base in one 16-byte record; run byte in the offset's top
   8 bits (one line per lookup level; aimed at the i9's 256 KiB L2). Neutral on this VM.
7. **One-pass tables**: runs per byte counted first, then one pass writes `off_l`, `off_f`
   (F-order scatter) and both bitmaps: tables 50–60 → 35–40 ms.
8. **Two-ended fusion**: a derived run shares its last `h` letters with *both* neighbours: the
   hitting chase at its right boundary covers its last anchor (the backward walk from it reaches
   the seed's left row `τ − 1` after `h` steps). Spelling now starts from whichever end has the
   deeper chase (source shifted back by `w − 1` from the right end). Held-out walked steps
   24,333,706 → 23,573,168 (reused 10,949,070); train 24,080,472 → 23,332,270.

### Train-split comparison with `v4d`, same process (descriptive; this VM)

`bench5 --split train`, baseline build, after step 8 (`data/train_bench5_baseline_repeats.tsv`;
both cells VOID, control spread 1.64 / 1.48): `C+E` medians WARM Open 197.66, `v4d` 437.01,
`w5` 478.46 (`1.09×` `v4d`); EVICT64 Open 143.92, `v4d` 403.84, `w5` 455.59 (`1.13×`). `w5`'s
`prop` (wavefront + spelling + emission tables) 353–372 ms against `v4d`'s 277–308; its run-space
tables 46–48 against `v4d`'s 77. On this machine the engineered arm does not beat `v4d`.
Interning measured by a throwaway stub (not kept): ~20–30 ms of the spelling phase; the walk
itself is ~5 ns a step and instruction-bound rather than latency-bound with 8 lanes.

### Single-letter factoring census (#2568 at `K = 1`, run space; train, counts only)

`factor5` (`data/factor5_train.txt`; explicit-column LF, census only): with `C′ = I(w[0]) ∪
{orig_ptr}` (15,898,884 rows, 15.1% of `n`), the C′-derived column has **937,561 runs** — more
than A's 748,369 — carrying **19,095,670** word bytes, each of which a C′-level constructor would
have to walk once; assembling A's words from C′-words then takes **4,143,371** hops. Total
`19.10M + 4.14M = 23.24M` against `23.33M` fused direct LF steps on the same blocks, before paying
a second wavefront for C′'s boundaries. Factoring saves nothing at `K = 1` in run space: the
registered exclusion holds on data, and #2568's own `E_sub` (`0.9467×`) is the matching figure.
Multi-context amortisation (`K ≥ 2`) remains the only factoring route and needs a multi-context
product.

## Local recipe run (held-out, this VM; descriptive, decides nothing)

`physical.sh` at `4e18bdd1` end to end (`data/local_vm_recipe/`: corpus SHA checked, `exact5` both
builds exact 116/116, both runs, `score5.py`). During part of it a train-split A/B of an
abandoned staging-buffer variant ran on another core, so these cells also carry that contention.

| build, cell | run 1 `w5/v4d` (paired lower) | run 2 `w5/v4d` | `w5/Open` | control spread run 1 / 2 |
|---|---:|---:|---:|---|
| baseline WARM | 1.177 (1/7) | 0.995 (3/7) | 2.54–3.43 | VOID / VOID |
| baseline EVICT64 | 1.067 (2/7) | 1.129 (1/7) | 2.68–3.19 | VOID / VOID |
| native WARM | **0.859 (6/7)** | 0.970 (5/7) | 2.30–2.50 | **1.15 VALID** / VOID |
| native EVICT64 | 0.878 (4/7) | 0.838 (5/7) | 2.29–2.46 | VOID / VOID |

Scored as the registration would: `UNDECIDED` (one valid cell). The native build runs `w5` at
`0.84–0.97×` `v4d`; the baseline build at `1.00–1.18×`. Open parity fails by `2.3–3.2×` in
every cell. The i9 run decides.

## Stage 2: decisive i9 run — STOP (frozen rule)

`bench-derived-wavefront` at ready pin `ee1c8875379c7429a69cdbd2eb4474914e88ea0d` (#2578 merge),
attempt `20261206T182559Z-ee1c8875379c`, bundle `derived-wavefront/run-20261206T182604Z.tar.gz` on
`evidence` commit `18d44b5b0ca14f57b5b6e556ab8516a02a14e185`, SHA-256
`29682f009a5a9fe0dd1ad3ac8f46905f561d97eeacea95188837966d12619e41` (checked); unpacked in
`data/i9/`. Machine verified from the bundle's `environment.txt`: Intel Core i9-10900K @ 3.70GHz,
`rustc 1.99.1`. `exact5` on the i9: 116/116 held-out exact for both builds, `off_run` and bands
identical to `v4e`. The arm timed is the registered mechanism with two-ended fused spelling
(step 8 above): each derived run is still spelled by one LF walk, started from the end whose
neighbouring hit chase is deeper.

All four cells valid in run 1 (control spread 1.0012–1.0053; run 2 agrees within 0.3%):

| build, cell | Open `C+E` | `v4d` `C+E` | `w5` `C+E` | `w5/v4d` (paired lower) | `w5/Open` |
|---|---:|---:|---:|---:|---:|
| baseline WARM | 112.25 | 244.08 | 336.63 | 1.379 (0/7) | 3.00 |
| baseline EVICT64 | 112.35 | 244.16 | 336.62 | 1.379 (0/7) | 3.00 |
| native WARM | 113.02 | 242.88 | 278.55 | 1.147 (0/7) | 2.46 |
| native EVICT64 | 113.11 | 243.13 | 278.66 | 1.146 (0/7) | 2.46 |

(ms, medians of 7 repeats summed over the 116 held-out blocks.) **(a) RECORD fails in every
cell; (b) OPEN PARITY fails in every cell. Verdict: STOP.**

Phase medians (WARM, ms): discover 24.2 both arms; tables `w5` 31.3 / 27.6 (baseline / native)
against `v4d` 47.8 / 49.9; `prop` `w5` 267.4 / 213.6 against `v4d` 160.6 / 157.5; `E` `w5`
13.7 / 13.2 against `v4d` 11.5 / 11.2.

What decides it: run-space tables do beat `v4d`'s table phase (by ~17–22 ms), but the wavefront
plus spelling (`w5`'s `prop`) costs 53–107 ms more than `v4d`'s whole elimination and interning.
The baseline build pays a further ~54 ms over native: baseline x86-64 has no `POPCNT`, and every
wavefront move and spelling step does one rank (a software popcount). On the i9 `v4d` runs at
2.15× Open (it was 2.2–2.8× on the VM), so the VM's native `0.84–0.97×` did not transfer: the i9's
256 KiB L2 penalises `w5`'s ~1 MB/block of rank records and offsets more than `v4d`'s band list.
The sibling investigation (#2576, `wf1`) prices the same question independently; its i9 bundle is
its own evidence.

Scope of the STOP: this mechanism — `L_D`'s run boundaries by the `Λ⁻¹` wavefront from L-run
starts, then one LF walk per derived run (fused with the hitting chases) — over rank bitmaps,
single context, on this product. It does not refute multi-context (`K ≥ 2`) factoring, a
different product, or a SIMD/unsafe kernel (B5) of the same walk.
