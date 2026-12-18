# Pre-construction Node Skipping in Open (`open-prebuild-node-skip`)

- **Investigation:** `decoder-composition--open-prebuild-node-skip`
- **Mechanisms:** `gap-overlap-and-direct-exit-node-skip`, `paired-gap-prebuild-pruned-induction`
- **Frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) at commit `25cbdd90290fcffe14a7e2c91cb085d5d7b8d053` (before any data or timing)
- **Control pin:** `c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b` (`origin/master`, integrated #3612 Qbase deferred-tour direct contiguous route)
- **Verdict (frozen rule 2): DECISIVE STOP (PAID-COST).** Pre-construction excision of $E_0 = R \cap B$ and whole pure strips removes **32.7%–37.8% of Open endpoint nodes** and **16.8%–20.7% of elimination steps** with 100% exactness and 0 fallbacks on real Wikidata blocks, yet **makes both induction (+3.8% to +24.0%) and the complete full-buffer `decode_parallel` call (+2.2% to +7.5% core-ms at W=4) slower** because the data-dependent two-pointer coordinate merge to discover $E_0$ costs more (+43.9 to +158.6 ms) than the cheap empty-word `0+0` elimination steps and literal sealing it removes (−26.1 to −44.8 ms).

No production `src/` edits, no i9 spend, no queue or 0.5.33 release changes. All builds and measurements ran in staged copies of `c85b6d2c` under the shared host lock `/tmp/mibz2-antigravity-1001-heavy.lock`.

## 1. Stage 0 Exact Structural Census (233 Real Wikidata Open Blocks)

Corpus: canonical `wikidata.bz2` (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 233 Open blocks, `n = 209,697,662` rows, `m = 26,567,581` retained rows, `ns = 755,021` thick strips).

A single linear two-pointer partition of $[0, n)$ by domain strips $D$ (`strips_raw`) and image strips $I$ (`image_order`) splits the block into four exact disjoint sets:

| Region | Rows | % of `n` | % of `m` | Pieces (merged) | Role |
|---|---:|---:|---:|---:|---|
| $E_0 = R \cap B$ (A-gap $\cap$ B-gap) | 21,672,913 | 10.34% | 81.58% | 447,386 | 0-step identity literals (`dst = ret_a`, `code = a`) |
| $D \setminus I$ (entries from $R$) | 4,894,668 | 2.33% | 18.42% | 275,894 (269,714) | Retained rows entering thick strips |
| $I \setminus D$ (exits to $R$) | 4,894,668 | 2.33% | 18.42% | 193,671 (187,898) | Thick strips exiting to retained rows |
| $D \cap I$ (thick core) | 178,235,413 | 85.00% | — | — | Thick-to-thick interior transitions |

Pre-construction pruning counts (all verified 233/233 arrow- and word-exact against stock `out_scratch_flat`):

| Rule | Exactness | Open nodes | Δ nodes | Elim steps | Δ steps |
|---|---:|---:|---:|---:|---:|
| Stock (`Q`) | 233/233 | 1,802,974 | — | 2,668,970 | — |
| **R1** (excise $E_0 = R \cap B$) | 233/233 | 1,212,633 | **−32.74%** | 2,221,584 | **−16.76%** |
| **R2b** (R1 + whole `dom_pure` [8.22%] & `img_pure` [3.31%]; 1.70% `iso_1step`) | 233/233 | 1,120,794 | **−37.84%** | 2,117,794 | **−20.65%** |
| **R2c** (split all strips to core $D \cap I$ only) | 233/233 | 1,371,585 | −23.93% | 2,121,297 | −20.52% |

Rule R3 link anatomy on `edges[0..m]` (`26,567,581` links): **72.32%** (`19,213,525`) are `E0 -> E0`, 9.26% `E0 -> non-E0`, 9.26% `non-E0 -> E0`, and 9.17% `non-E0 -> non-E0`.

Both R1 and R2b cleared the Stage 0 structural bar (≥ 25% node removal). R2c was dropped because splitting mixed strips inflated surviving node count relative to R1/R2b.

## 2. Stage 1 & 2 Verification and Matched Measurements (Wikidata ×4)

Five safe-Rust candidate arms were staged on `c85b6d2c` (`arms_impl.rs`, `stage_arms.py`) with exact fallback to stock `out_scratch_flat` and `decode_parallel_shaped`:
- **`Q`**: Unchanged Qbase control (`c85b6d2c`).
- **`H`**: Unpruned `#3449` paired-gap (`hole.rs` at `c8134358`) ported onto `c85b6d2c` with `rle_meta`.
- **`R1`**: Rule R1 ($E_0$ excision) on `out_scratch_flat` (`FlatSliceElim`, 4-way merge over strips).
- **`R1H`**: Rule R1 composed with `#3449` paired-gap.
- **`R2H`**: Rule R2b ($E_0$ + whole pure-strip pre-contraction) composed with `#3449` paired-gap.
- **`R1G`** *(rescue)*: Gap-only two-pointer merge for Rule R1 on `out_scratch_flat` — eliminates Loop 1 (strip width/word written inline during A-advance), skips all synchronization inside $D \cap I$ (85% of `n`), merges only the `544k` A-gaps against `503k` B-gaps, and register-hoists `e0_start` in sealing.

**Verification:** Every arm (`Q`, `H`, `R1`, `R1H`, `R2H`, `R1G`) passed byte-exact verification on all 838,800,784 B of Wikidata ×4 at both `W=4` and `W=1`, all 18 truncation/corruption/tiny malformed-input parity checks, and 0 fallbacks across all 932 Open blocks. `R1G` additionally passed all `open::` and `placed::` library unit tests (`cargo test --release --lib`).

### Full-Buffer Rust `decode_parallel` (Wikidata ×4, Uninstrumented, Paired Interleaved Rounds)

| Run | Arm | Median API ms | Median core ms | `arm/Q` API [95% CI] | `arm/Q` core [95% CI] | Peak VmHWM |
|---|---|---:|---:|---|---|---:|
| W=4, 10 rounds (`uninst_w4.jsonl`) | `Q` | 709.48 | 2795.59 | 1.0000 | 1.0000 | 1089.2 MiB |
| | `H` (#3449) | 710.39 | 2814.76 | 1.0009 [0.9721, 1.0306] | 1.0052 [0.9840, 1.0270] | 1088.1 MiB |
| | `R1` | 732.96 | 2877.14 | 1.0246 [0.9999, 1.0498] | 1.0254 [1.0032, 1.0482] | 1089.2 MiB |
| | `R1H` | 742.87 | 2930.41 | 1.0469 [1.0281, 1.0661] | 1.0505 [1.0345, 1.0668] | 1089.1 MiB |
| | `R2H` | 766.65 | 3018.06 | 1.0751 [1.0567, 1.0938] | 1.0747 [1.0565, 1.0932] | 1090.0 MiB |
| W=4, 10 rounds (`r1g_w4.jsonl`) | `Q` | 717.07 | 2828.08 | 1.0000 | 1.0000 | 1088.4 MiB |
| | **`R1G` (rescue)** | **736.71** | **2876.72** | **1.0256 [0.9952, 1.0570]** | **1.0215 [1.0046, 1.0387]** | **1088.9 MiB** |
| W=1, 5 rounds (`r1g_w1.jsonl`) | `Q` | 2883.20 | 2836.50 | 1.0000 | 1.0000 | 1063.5 MiB |
| | **`R1G` (rescue)** | **2982.73** | **2963.38** | **1.0529 [0.9403, 1.1790]** | **1.0495 [0.9443, 1.1665]** | **1064.8 MiB** |

### Component Attribution (`stage_diag`, W=1, Wikidata ×4 = 932 Open blocks, 0 fallbacks)

| Suite | Arm | Nodes (×4) | Steps (×4) | `discover_build` | `elim` | `release` | `seal` | **`induce_total`** | `wire` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `diag_w1.jsonl` (n=3) | `Q` | 7,211,896 | 10,675,880 | 92.07 ms | 256.18 ms | 7.65 ms | 94.36 ms | **450.27 ms** | 116.15 ms |
| | `H` | 7,211,896 | 10,675,880 | 62.83 ms | 267.46 ms | 23.29 ms | 91.02 ms | **444.04 ms** | 118.66 ms |
| | `R1` | 4,850,532 | 8,886,336 | 164.12 ms | 221.70 ms | 10.11 ms | 93.33 ms | **488.85 ms** | 116.53 ms |
| | `R1H` | 4,850,532 | 8,886,336 | 155.33 ms | 243.85 ms | 12.69 ms | 88.00 ms | **496.92 ms** | 121.01 ms |
| | `R2H` | 4,483,176 | 8,471,176 | 221.42 ms | 224.15 ms | 13.09 ms | 99.72 ms | **558.31 ms** | 120.41 ms |
| `diag_r1g_w1.jsonl` (n=2) | `Q` | 7,211,896 | 10,675,880 | 95.23 ms | 260.94 ms | 7.86 ms | 99.28 ms | **463.30 ms** | 121.95 ms |
| | **`R1G`** | **4,850,532** | **8,886,336** | **139.09 ms** | **240.55 ms** | **9.13 ms** | **92.29 ms** | **481.05 ms** | **116.80 ms** |

## 3. Accounting: What Disappeared vs What It Cost

- **What work disappeared:**
  - `R1` / `R1G` removed **2,361,364 nodes (−32.74%)**, **1,789,544 elimination steps (−16.76%)**, and **1,835,964 literal bands (−55.44%)** across Wikidata ×4. Downstream (`elim + release + seal`) dropped by **−33.1 ms** in `R1` (`358.2 -> 325.1 ms`) and **−26.1 ms** in `R1G` (`368.1 -> 342.0 ms`).
  - `R2H` removed **2,728,720 nodes (−37.84%)** and **2,204,704 steps (−20.65%)**, saving **−44.8 ms** downstream over `H`.
- **What it cost to remove it:**
  - Discovering $E_0 = R \cap B$ requires synchronizing two independently ordered gap streams (`2.18M` A-gaps vs `2.01M` B-gaps across ×4) with unpredictable overlap branching and interleaved `strips_raw[3*jb]` lookups. Even in the gap-only rescue `R1G` (which eliminated Loop 1 and skipped all $D \cap I$ synchronization), `discover_build` still cost **+43.9 ms** over `Q` (`95.2 -> 139.1 ms`, ~24.5 ns per excised $E_0$ step), exceeding the ~15–19 ns per step that `FlatSliceElim` pays on empty-word `tape.put(0, 0) -> 0` steps.
  - Adding whole-strip purity (`R2H`) added another **+66.1 ms** of discovery/event buffering (`155.3 -> 221.4 ms`) to save only **−19.7 ms** of elimination.
- **Did the complete decoder get faster?** **No.** Every pruned arm regressed full-buffer Wikidata ×4 `decode_parallel` core-ms at W=4 (`R1G` +2.15% `[1.0046, 1.0387]`, `R1` +2.54%, `R1H` +5.05%, `R2H` +7.47%). Unpruned `#3449` paired-gap `H` was neutral (`1.0009 [0.9721, 1.0306]` API, `1.0052` core-ms; −29.2 ms faster node build offset by +11.3 ms slower `hole_reduce` and +15.6 ms slower `hole_release`).

## 4. Smallest Justified Next Experiment

Close coordinate-merge pre-construction excision of $E_0$ and pure strips before Open induction. Because `85.0%` of `n` lies in the thick core $D \cap I$ and `E0` steps are already cheap (`0+0` no-copy steps), the smallest justified next experiment on temporary-map work is to target either:
1. **The `FlatSlice` copy/pointer cost inside the 8.9M non-`E0` core steps** (where actual byte concatenation occurs) without paying a per-gap coordinate merge, or
2. **Skipping link creation/chasing on the 72.3% `E0 -> E0` retained links** without expanding Rauzy-Veech induction (note: per `dead-ends.tsv:139` and `splice-contraction-step`, any mechanism here must avoid per-row elimination or O(m) post-passes).

## 5. Reproduction

```sh
# Stage 0 exact structural census
python3 research/composition-probes/open-prebuild-node-skip/stage_census.py c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b /tmp/p3-census
# Stage 1 & 2 arms (Q, H, R1, R1H, R2H, R1G)
python3 research/composition-probes/open-prebuild-node-skip/stage_arms.py c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b /tmp/p3-arms
# Score archived raw results
python3 research/composition-probes/open-prebuild-node-skip/score.py score research/composition-probes/open-prebuild-node-skip/results/uninst_w4.jsonl Q
python3 research/composition-probes/open-prebuild-node-skip/score.py score research/composition-probes/open-prebuild-node-skip/results/r1g_w4.jsonl Q
python3 research/composition-probes/open-prebuild-node-skip/score.py score research/composition-probes/open-prebuild-node-skip/results/diag_w1.jsonl Q
python3 research/composition-probes/open-prebuild-node-skip/score.py score research/composition-probes/open-prebuild-node-skip/results/diag_r1g_w1.jsonl Q
```
