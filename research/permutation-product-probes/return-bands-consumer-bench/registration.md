# Registration: Matched prebuilt consumer benchmark for sparse `k`-gram BWT intervals, `d`-balanced return bands (original vs rank coordinates), and RePair references (`F1a`/`F1b`/`F4a`)

Frozen on 1 December 2026 on `origin/master` `12587e49` before any implementation, corpus build, or timing measurement. Claim: `permutation-product-discovery`.

## Primary sources and unanswered question

Four consecutive structural receipts established exact `d = 2` balanced labelled return bands on real Wikidata blocks without measuring consumer wall time:

1. [`2026-11-30-return-band-balanced.md`](../../../frontier/atlas/products/2026-11-30-return-band-balanced.md): proved `ff/vis <= 1.55` and `ff_max <= 4` on `fbucket_top1` and `prefix_12pct`, leaving consumer wall time unmeasured.
2. [`2026-11-30-return-band-sparse-limits.md`](../../../frontier/atlas/products/2026-11-30-return-band-sparse-limits.md): proved that a single contiguous `k`-gram BWT interval (`top_2gram`: `4.75 M` held-out visits, `B_bal = 0.96 M`; `top_3gram`: `2.83 M` held-out visits, `B_bal = 0.87 M`, `edge8 = 36.82 MB < F1b 47.25 MB`) matches `F1a`/`F1b` visit counts with zero RePair grammar pass, while naming the cold 1-use dictionary tail (`U_1 = 14.2–16.8% n`, touched by `7.4–12.1%` of visits) and fast-forward navigation as the key risk to consumer speed.
3. [`2026-12-01-sparse-labelled-coordinates.md`](../../../frontier/atlas/products/2026-12-01-sparse-labelled-coordinates.md): proved exact rank-coordinate compression/lifting (`B_lift <= B + 2(a - 1)`) and named a matched prebuilt consumer comparison of original sparse bands vs rank bands as the smallest next experiment.
4. [`docs/journal/2026-11-24-algorithm-level/ideal-permutation-structures/results.md`](../../../docs/journal/2026-11-24-algorithm-level/ideal-permutation-structures/results.md) (`examples/ideal_permutation_structures.rs`): established the held-out 116-block split, 64 MiB L3-eviction sweep, and prebuilt consumer controls (`ctrl_open_fwd_4lane`, `F1a`, `F1b`, `F4a`).

This experiment directly resolves three questions on the frozen 116 held-out Wikidata blocks:

- **Q1 (`k`-gram direct row-edge consumer vs `ctrl_open_fwd_4lane` and RePair `F1a`/`F1b`/`F4a`):** Does a single contiguous `k`-gram BWT interval (`top_2gram` or `top_3gram`) stored in the exact `DictReturnMap` `4 B/anchor` format (zero RePair pass, zero fast-forward) beat `ctrl_open_fwd_4lane` and approach `F1a`/`F1b`/`F4a` in real warm and L3-cold consumer wall time, or does its `7.4–12.1%` cold 1-use dictionary tail erase the visit reduction?
- **Q2 (`d = 2` balanced return-band consumer vs `ctrl_open_fwd_4lane` and vs direct row edges):** Does a `d = 2` balanced band consumer (`16 B/band`, `ff_max <= 4`) beat `ctrl_open_fwd_4lane`, and what is the exact `band / edge` wall-time overhead on the identical `top_2gram` and `top_3gram` anchor sets (in both 1-lane and 4-lane traversal, warm and L3-cold)?
- **Q3 (Original sparse bands vs rank-coordinate bands):** On `top_2gram` (`d = 2`, 1-lane), how do original-coordinate sparse bands compare to rank-coordinate bands (charging the `12 * a`-byte component directory and initial rank lookup) in exact band count, total bytes, and warm/cold consumer wall time?

## Contract, scope, and non-claims

- Standalone probe crate under `research/permutation-product-probes/return-bands-consumer-bench/` (`#![forbid(unsafe_code)]`, public `mibz2` API only, zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`, zero workstation runs).
- Prebuilt consumer measurement only: offline construction time is measured and reported separately for every arm, never conflated with online construction or decoder adoption.
- Every arm must emit the **exact** decoded bytes matching `mibz2::bwt::walk` on every block (all 116 held-out primary Wikidata blocks + a synthetic exactness suite covering `n = 1`, `n = 2`, periodic `(abac)^4`, dense random, run-heavy, and multi-cycle inputs) before any timing pass begins. Every `d = 2` band arm must satisfy `ff_max <= 4`.
- Full byte accounting is reported for every arm (no hidden output buffer, transcript, selector, or uncharged directory):
  - `DictReturnMap` (edge arms): `4 * edges.len() + 4 * extra.len() + 16 * inline16.len() + lens.len() + spelling.len() + (112 if 4-lane else 0)`.
  - `BandReturnMap` (original-coordinate `d = 2` band arms): `4 * band_lo.len() + 12 * band_body.len() + 16 * inline16.len() + lens.len() + spelling.len() + (112 if 4-lane else 0)`, where `band_lo` has `nb + 1` entries (`u32::MAX` sentinel included in byte total) and `band_body` has `nb` entries of `{ shift: i32, dst_band: u32, word_code: u32 }` (`16 B/band + 4 B sentinel`).
  - `RankBandReturnMap` (`top_2gram_rank_band_1lane`): same as `BandReturnMap` plus `12 * components.len()` bytes for `(lo: u32, hi: u32, start_rank: u32)`, with the initial rank lookup of `orig_ptr` executed inside the timed consumer call.
  - Non-literal dictionary payload (`dict_payload_bytes`, distinct multi-byte words) and 1-use dictionary bytes (`U_1`) are also reported separately so totals reconcile against both `ideal-permutation-structures` and `return-bands-sparse-limits`.

## Frozen arm matrix (15 arms)

All arms share the exact same `inline16` + `lens` + `spelling` word emission kernel and reusable `out` buffer (`n + 16` B):

| # | Arm | Anchor family | Representation | Lanes |
|---:|---|---|---|---:|
| 1 | `ctrl_open_fwd_1lane` | `l_le_16` (production Open) | `DictReturnMap` | 1 |
| 2 | `ctrl_open_fwd_4lane` | `l_le_16` (production Open, shipped `v0.5.23`) | `DictReturnMap` | 4 |
| 3 | `ref_f1a_1lane` | RePair `F1a_repair_inl16` (`tau = 2`, `<= 16 B`) | `DictReturnMap` | 1 |
| 4 | `ref_f1b_1lane` | RePair `F1b_repair_unb` (`tau = 2`, unbounded) | `DictReturnMap` | 1 |
| 5 | `ref_f4a_4lane` | RePair `F1b_repair_unb` (`tau = 2`, unbounded) | `DictReturnMap` | 4 |
| 6 | `top_2gram_edge_1lane` | `I(top_2gram) U {orig_ptr}` | `DictReturnMap` | 1 |
| 7 | `top_2gram_edge_4lane` | `I(top_2gram) U {orig_ptr}` | `DictReturnMap` | 4 |
| 8 | `top_3gram_edge_1lane` | `I(top_3gram) U {orig_ptr}` | `DictReturnMap` | 1 |
| 9 | `top_3gram_edge_4lane` | `I(top_3gram) U {orig_ptr}` | `DictReturnMap` | 4 |
| 10 | `fbucket_top1_band_1lane` | `F_bucket(top1) U {orig_ptr}` | `BandReturnMap` (`d = 2`) | 1 |
| 11 | `top_2gram_band_1lane` | `I(top_2gram) U {orig_ptr}` | `BandReturnMap` (`d = 2`, orig) | 1 |
| 12 | `top_2gram_rank_band_1lane` | `I(top_2gram) U {orig_ptr}` | `RankBandReturnMap` (`d = 2`, rank) | 1 |
| 13 | `top_2gram_band_4lane` | `I(top_2gram) U {orig_ptr}` | `BandReturnMap` (`d = 2`, orig) | 4 |
| 14 | `top_3gram_band_1lane` | `I(top_3gram) U {orig_ptr}` | `BandReturnMap` (`d = 2`, orig) | 1 |
| 15 | `top_3gram_band_4lane` | `I(top_3gram) U {orig_ptr}` | `BandReturnMap` (`d = 2`, orig) | 4 |

## Corpus, split, environment, repeats, and validity gate

- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` via `bench/wikidata.py` (exact SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 primary blocks with `1/64 <= r/n < 0.21`).
- **Held-out split:** last 116 of the 233 primary blocks (`104,398,845` output bytes), matching `ideal-permutation-structures` and `return-bands-sparse-limits`. Zero parameters fitted on held-out.
- **Builds:** both **baseline x86-64** (`cargo build --release`) and **`-C target-cpu=native`** (`RUSTFLAGS="-C target-cpu=native" cargo build --release`).
- **Execution:** pinned to CPU 0 (`taskset -c 0`), single-threaded, **7 interleaved order-reversed repeats** (forward arm order on even repeats, reversed on odd repeats) under both:
  - **Warm:** untimed per-block warm-up pass immediately before timing block `i`, summed over all 116 blocks;
  - **Cold/streaming:** 64 MiB cache-eviction sweep (`> 45 MiB` L3) immediately before timing the full 116-block pass.
- **Contention validity gate:** record `/proc/loadavg` before and after each build's benchmark. If `ctrl_open_fwd_4lane` repeat `max / min > 1.25` in warm or cold mode, mark that timing run **VOID (contended)** and do not claim a witness.
- **Time budget:** `<= 600 s` total wall time across both builds.

## Frozen decision rules (C2: never relaxed after data)

1. **Q1 (`k`-gram direct-edge witness):** `top_3gram_edge_4lane` or `top_2gram_edge_4lane` earns **VERIFIED PREBUILT CONSUMER WITNESS** iff:
   - 100% exact byte identity on all 116 held-out blocks and all synthetic cases;
   - Uncontaminated control spread (`ctrl_open_fwd_4lane` `max / min <= 1.25`);
   - Full charged representation bytes `<= ctrl_open_fwd_4lane`;
   - Median wall ratio vs `ctrl_open_fwd_4lane` is `<= 0.65x` with zero `min..max` repeat overlap in **both** warm and cold modes across **both** baseline and native builds.
   - Separately report `top_3gram_edge_4lane / ref_f4a_4lane` warm vs cold to isolate any cold 1-use dictionary penalty.
2. **Q2 (`d = 2` balanced band witness & band-vs-edge trade-off):** A `d = 2` balanced band arm earns **VERIFIED PREBUILT BAND WITNESS** iff:
   - 100% exact byte identity and `ff_max <= 4` on all 116 held-out blocks and synthetic cases;
   - Uncontaminated control spread (`<= 1.25`);
   - Full charged representation bytes `<= ctrl_open_fwd_4lane`;
   - Median wall ratio vs `ctrl_open_fwd_4lane` is `<= 0.75x` with zero `min..max` repeat overlap in **both** warm and cold modes across **both** baseline and native builds.
   - Report the exact 2x2 `(band / edge)` ratio on `top_2gram` and `top_3gram` (1-lane and 4-lane, warm and cold).
3. **Q3 (Original vs rank-coordinate bands):** On `top_2gram` (`d = 2`, 1-lane), verify `B_orig - B_rank <= 2 * (a - 1)` on 116/116 blocks, exact byte identity, full charged bytes (including `12 * a` component directory), and exact `rank / orig` wall ratio (warm and cold, baseline and native).
