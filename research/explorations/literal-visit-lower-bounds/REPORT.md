# Why 81.6% of Open's Inverse-BWT Visits Produce Only 10.3% of Output Bytes

**Investigation:** `explore--literal-visit-lower-bounds` (mechanism: `literal-visit-necessity-and-ooo-cost`)  
**Branch:** `research/literal-visit-lower-bounds` (cut from `origin/master` `8e2cd55097`)  
**Pinned sources:** `b95d013c8803a65014a7b84bb305a2fd3fc3c377:research/uc-intermediate`, `e1a43808c12b5fd9e3b2947037d727cb35fcbc10:research/explorations/compressed-front-end`  
**Corpora (exact SHA-256 verified):**
- `corpora/wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): 233 Open blocks (`train` ord < 117: 117 blocks; `held` ord >= 117: 116 blocks; `n = 209,697,662`, `m = 26,567,581`).
- `corpora/wikidata-distinct.bz2` (`cfa7f4a454f3a2080f240ef02a989baf57529113d2c02cba9c69e7afb1d92b00`): 119 sampled full blocks (every 25th; `dev` ord % 50 == 0: 60 blocks; `held` ord % 50 == 25: 59 blocks; `n = 107,094,661`, `m = 24,017,439`).
- `research/composition-probes/whole-pool-parallel-copy/text-x8.bz2`: 2 non-Wikidata Open-admitted blocks (`n = 1,799,966`, `m = 922,982`).

**Frozen bar:** **9.80 ms x1 net** (`MODEL.md` §0, 3% of 125.77 ms wall at 0.385 wall/x1).  
**Verdict:** **Scoped STOP** — no genuinely new non-W1, non-STOP mechanism tested clears the frozen **9.80 ms x1 net** bar on train or held-out inputs.

---

## 1. Executive Summary

1. **Why 81.6% of visits carry 10.3% of bytes (exact data-level cause):**
   Across all 233 Wikidata x1 Open blocks, **57.3%** of all literal visits (**46.7% of ALL `m` visits**, `12,413,253` visits) are **incompressible cryptographic randomness**:
   - **UUIDv4 statement IDs** (`$<8-4-4-4-12>`): **36.6%** of literal visits (**29.9% of all `m`**); **100.0000% unique** on x1 (`221,253 / 221,253`), **99.9901% unique** on distinct (`131,110 / 131,123`), **99.84% literal**, `H(c_t | c_{t-1}) = 4.06 b/B`.
   - **SHA-1 hashes** (`"hash":"<40 hex>"`): **20.6%** of literal visits (**16.8% of all `m`**); conditional entropy **`H(c_t | c_{t-1}) = 3.9958 b/B`** (indistinguishable from uniform 16-hex white noise = `4.0000 b/B`!). On x1, **47.83%** of SHA-1 spans repeat `> 16×` and are **already absorbed into thick strips (`0.00/40` literal visits!)**; the remaining **52.17%** (`<= 16×`) contribute `37.77/40` literal visits each.
   - **Q-IDs & numbers** (`Q<digits>` / numeric spans `>= 3`): **19.3%** of literal visits (**15.8% of all `m`**).
   - Together, `sha1_hash + uuid + qid_or_num` = **76.6% of all literal visits (62.5% of all `m`)** on x1 and **69.2% of lit (53.2% of all `m`)** on distinct.
   - By contrast, on non-Wikidata `text-x8`, 33..64 B streaks are **0.50%** of literal visits (vs **52.21%** on x1 and **48.30%** on distinct!).

2. **Algebraic cause (exact lower bounds I1–I3, 0 violations in 5,225 small cases + 354 real blocks):**
   By Theorem I1, `|R_lit| = |R| - |{y in S : psi(y) in R}|`. On Wikidata x1, `|R|/n = 0.1267`, yet `P(psi(x) in R | x in R) = 0.8158` (**6.44× enrichment** over a random bijection; `3.43×` on distinct; `1.35×` on `text-x8`). Because `LIMIT` sweeps across `{4, 8, 12, 16, 24, 32}` keep `lit/m` pinned at **80.3–82.1%** (x1) and **76.6–77.3%** (distinct), the **81.6%** ratio is an invariant of strong thin/thick clustering driven by unique random payloads, not an accidental tuning artifact.

3. **Visit count (81.6%) vs elapsed time (~19–22% of the call):**
   On the 0.5.38 `~303 ms x1` direct call (`MODEL.md` §1), literal visits account for **~58–67 ms x1 (~19–22%)**, not 81.6%:
   - `front_ranks` (OutQ16 pushes, residual ~8–12 ms): `86.1%` of thin runs are pure literal -> **~7–10 ms x1**
   - `arena + eliminate` (28.0–34.4 ms): **0% direct** (thick strips only)
   - `seal` (10.8 ms): ~55% of shipped bands are literal (no dict entry / dedup / RLE1 scan) -> **~2–4 ms x1**
   - `wire_fwd_edges_aa` (20.42 ms): 81.6% of `m` rows (sequential per 88.5-row band) -> **~14–16 ms x1**
   - `chase_pages` (29.2 ms): 81.6% of hops (better L2 locality: 88.4% `<= 256 KiB` vs 72.1% non-lit) -> **~22–24 ms x1**
   - `Program::emit` in-loop (31.5 ms): `21.67M × 2.98 cyc` = **13.2 ms x1** (**42%** of spelling in-loop, whereas the **6.4% LONG visits** take **52%** = 16.4 ms!)
   - Byte-proportional floor (`first touch + CRC + RLE1 + stores`) on 10.34% of bytes: **~9.4 ms x1** (not removable by visit-structure changes).

4. **Independent refutations under the `e1a43808` Coffee Lake OoO simulator (`cfe-sim`):**
   Every candidate tested failed the frozen **9.80 ms x1 net** bar *before* any production implementation:
   - `chase_N192` / `chase_N384`: **+3.1% / +7.5% SLOWER** in OoO cycles on Wikidata block 73 despite cutting corpus turn waste (`21.59% -> 13.40% / 10.81%`), due to segment-close mispredicts (`1,107 -> 1,478 / 1,954`) and extra partial-page L2 misses (`+26.4 / +85.2 KiB/blk`).
   - `chase_BAL96` (unreachable zero-imbalance oracle): **-16.5%** OoO cycles on block 73 (`15.96%` waste on b73; `21.59%` corpus mean = **~6.3 ms x1 ceiling < 9.80 ms x1 bar**).
   - `chase_skip_idle` (branch in inner loop): **+51.7%** OoO cycles (`916,817` vs `604,302`).
   - `spell_no_lit_slot` (branch `w < 256` to skip `slots[0..256]` + `widths[0..256]` + 16 B overshoot): **-18.2% insts, -22.3% issue slots, -5.0% L1 misses**, yet **+9.1% SLOWER** (`659,187` vs `604,014` cyc) because mispredicts nearly doubled (`7,369 -> 13,747`). Under `oracle=1`, it drops **-21.3%** (`399,875 -> 314,532` cyc), proving branch mispredicts — not instruction count — are the binding wall (independently confirming `dead-ends.tsv:35`).
   - `LIMIT` sweep (`16 -> 8` loses `~10 ms x1`; `16 -> 24` saves at most `~0..+1.5 ms x1` before L3-cliff traffic penalty from `+72 KiB/blk` `edges[]`).
   - Oracle-only `SHA-1` `k=9..16` strip promotion: `2,032,336` lit visits (`+3.88 ms x1` gross after adding `55,750` LONG spells) minus `~4.1 ms x1` strip/elim construction = **~-0.2 ms x1 net**.

---

## 2. Exact Lower Bounds & Identities (Exhaustive + Real Captures)

Script: `scripts/exhaustive_lower_bounds.py` + `probe/src/main.rs`.  
Zero violations across **5,225 small/random cases** (all primitive binary strings `n=2..12`, `LIMIT in {1,2,3}`: 2,235; all primitive ternary `n=2..8`, `LIMIT in {1,2}`: 2,630; random/motif `n=150..600`: 360) AND **354 real Open blocks** (233 Wikidata x1, 119 distinct, 2 `text-x8`):

- **I1 (Exit conservation):** `|R_lit| = |R| - |{y in S : psi(y) in R}|`, where `S = [0,n) \ R`.
- **I2a (Unconditional thin-run monotonicity):** For adjacent retained rows `r_i = r_{i-1} + 1` in `R_lit` sharing F-bucket `b`, `qrank(psi(r_i)) == qrank(psi(r_{i-1})) + 1` unconditionally (0 exceptions).
- **I2b (Exact gap-break criterion):** Across a thick-strip gap `r_i > r_{i-1} + 1`, `qrank(psi(r_i)) > qrank(psi(r_{i-1})) + 1` **iff** there exists a strip row `z in (r_{i-1}, r_i)` with `F[z] = b` and `psi(z) in R` (1,244 gap breaks in small suite, 143,986 in x1, 121,810 in distinct, 6,268 in `text-x8`, 0 exceptions).
- **I3 (Queue-rank vs row-rank invariance):** Row jumps caused by thick strips in `L[b]` do not break `OutQ16` contiguity (71,654 in small suite, 12,677,563 in x1, 11,557,534 in distinct, 295,480 in `text-x8`).

---

## 3. Multi-Corpus Quantitative Distribution

Raw outputs: `results-x1.txt`, `results-distinct.txt`, `classify-x1.txt`, `classify-distinct.txt`, `uniqueness-x1.txt`, `uniqueness-distinct.txt`, `limit-sweep-x1.txt`, `limit-sweep-distinct.txt`.

### 3.1 Structural comparison across corpora

| Metric | x1-TRAIN (117) | x1-HELD (116) | distinct-DEV (60) | distinct-HELD (59) | `text-x8` (2) |
|---|---:|---:|---:|---:|---:|
| `m/n` (`n/m`) | 0.1239 (8.07) | 0.1296 (7.72) | 0.2250 (4.44) | 0.2235 (4.47) | 0.5128 (1.95) |
| `lit/m` (`lit/n`) | 81.99% (10.15%) | 81.18% (10.52%) | 76.75% (17.27%) | 77.02% (17.22%) | 69.30% (35.54%) |
| `short/m` (mean B) | 11.61% (5.58 B) | 12.37% (5.45 B) | — | 17.74% (5.18 B) | 30.47% (3.94 B) |
| `long/m` (mean B, % of `n`) | 6.41% (103.1 B, 81.8%) | 6.45% (96.6 B, 80.8%) | — | 5.24% (53.1 B, 62.3%) | 0.23% (24.8 B, 2.9%) |
| Clustering `P(R\|R)/P(R)` | 6.62× | 6.27× | — | 3.45× | 1.35× |
| `S -> R` exit rate | 0.0255 | 0.0280 | — | 0.0662 | 0.3231 |
| Maximal lit bands/blk (rows/band) | 990.7 (92.2) | 1,112.8 (85.1) | — | 1,627.6 (95.2) | 5,978.5 (53.5) |
| `I2b` gap_qrank / lit pairs | 0.645% | 0.698% | — | 0.660% | 0.999% |
| Thin runs: pure_lit / **mixed** / pure_nl | 86.27% / **0.08%** / 13.65% | 85.89% / **0.09%** / 14.01% | — | 81.19% / **0.11%** / 18.69% | 70.61% / **0.48%** / 28.90% |
| `edges[..m]` 64B: pure_lit / mixed / pure_nl | 77.97% / 6.44% / 15.59% | 76.78% / 7.22% / 16.00% | — | 73.68% / 5.74% / 20.58% | 61.85% / 15.03% / 23.12% |
| Hop `\|psi_R(x)-x\| > 256 KiB` (lit vs nl) | 11.49% vs 27.96% | 11.79% vs 27.76% | — | 30.05% vs 44.39% | 70.29% vs 68.65% |
| Literal streak mean (33..64B share) | 9.12 (53.23%) | 8.53 (51.22%) | — | 6.21 (48.66%) | 3.45 (0.50%) |
| `Chase N=96` waste (partial + idle_tail) | 21.05% (1.06+19.99) | 22.11% (1.00+21.11) | — | 20.18% (0.61+19.58) | 15.46% (0.28+15.18) |
| `Chase N=96` rounds `<12` (`1..3`) live | 28.90% (17.24%) | 30.29% (18.60%) | — | 28.09% (17.60%) | 24.09% (12.38%) |

### 3.2 Exhaustive literal-visit origin & entropy (Wikidata x1 and distinct)

| Class | x1-TRAIN (% lit / % `m`, `w=1`%) | x1-HELD (% lit / % `m`, `w=1`%) | distinct-DEV (% lit / % `m`, `w=1`%) | distinct-HELD (% lit / % `m`, `w=1`%) |
|---|---:|---:|---:|---:|
| `uuid` (`$<8-4-4-4-12>`) | 38.49% / 31.55% (85.6%) | 34.82% / 28.27% (85.7%) | 25.21% / 19.35% (86.4%) | 25.78% / 19.85% (86.4%) |
| `sha1_hash` (`"hash":"<40 hex>"`) | 18.99% / 15.57% (13.0%) | 22.26% / 18.07% (16.6%) | 21.59% / 16.57% (43.2%) | 21.62% / 16.65% (43.3%) |
| `qid_or_num` | 20.27% / 16.62% (31.8%) | 18.37% / 14.91% (27.2%) | 21.97% / 16.86% (25.5%) | 22.17% / 17.07% (25.8%) |
| `url_or_esc` (other >= 33B) | 2.36% / 1.94% (44.4%) | 2.38% / 1.93% (37.9%) | 2.20% / 1.69% (56.9%) | 2.20% / 1.70% (55.6%) |
| `streak_9_32` | 9.08% / 7.44% (17.9%) | 9.80% / 7.96% (16.4%) | 8.69% / 6.67% (31.2%) | 8.39% / 6.46% (32.0%) |
| `streak_1_8` | 10.82% / 8.87% (12.2%) | 12.37% / 10.04% (12.0%) | 20.34% / 15.61% (18.9%) | 19.84% / 15.28% (19.1%) |

**23-byte hex/UUID F-subset (`[0-9], [A-F], [a-f], '-'`):**
- **x1-TRAIN:** 72.44% of `m` (`315.4 KiB/blk` of `edges[]`, max 646.0 KiB), **97.00% literal** (`85.71%` of all lit).
- **x1-HELD:** 70.83% of `m` (`322.6 KiB/blk` of `edges[]`, max 681.7 KiB), **96.55% literal** (`84.23%` of all lit).
- **distinct-HELD:** 66.67% of `m` (`523.9 KiB/blk` of `edges[]`, max 609.6 KiB), **96.21% literal** (`83.28%` of all lit).
- Note: **315–524 KiB exceeds the 256 KiB L2 cache** on both corpora!

**Uniqueness & conditional entropy (`uniqueness-*.txt`, `classify-*.txt`):**
- **x1:** UUIDs `221,253/221,253` (**100.0000%** unique); SHA-1 `freq==1` 8.29%, `<=16` 52.17% (`37.77/40` lit), `>16` 47.83% (`0.00/40` lit). Literal 4-grams `freq<=16`: 87.58%, 8-grams `freq<=16`: 93.68%, `LZ-seen-before`: 57.36% (4-gram) / 39.25% (8-gram).
- **distinct:** UUIDs `131,110/131,123` (**99.9901%** unique); SHA-1 `freq==1` 39.32%, `<=16` 81.90% (`39.69/40` lit), `>16` 18.10% (`0.00/40` lit). Literal 4-grams `freq<=16`: 78.06%, 8-grams `freq<=16`: 90.43%.
- **Entropy:** `sha1_hash` `H1 = 3.9998`, `H(c_t|c_{t-1}) = 3.9958 b/B` (x1) / `3.9980 b/B` (distinct); `uuid` `H(c_t|c_{t-1}) = 4.06 b/B` (x1) / `4.15 b/B` (distinct).

---

## 4. Representation-Induced vs Necessary Work

| Stage | What literal visits actually pay | Necessary vs representation-induced |
|---|---|---|
| `front_ranks` | `6.80M` width-1 `uuid` runs (`62.7%` of all `w=1` runs, `47.3%` of all thin runs) each emit a 32 B AVX2 iota store into `OutQ16` | **Representation-induced** 16× write amp (2 B used / 32 B); run-width narrowing already STOPped on mispredict cliff (`dead-ends.tsv:73`) |
| `arena + elim` | 0 direct work on literal visits | Already excluded |
| `seal` | ~1,051 maximal (~1,970 shipped) literal bands/blk | Already amortised across **88.5 rows/band** (x1) / **94.4** (distinct) |
| `wire_fwd_edges_aa` | 1 sequential `u16` read + 1 sequential `u32` write per literal row inside each band | `code` (0 bits needed on 96.8% of `hex23` since `F[x]` is known from `C[256]`) is stored redundantly in 32-bit `edges[x]` |
| `chase_pages` | 1 random `u32` load (L2/L3) + 1 `u16` write to `buf.pre` (2× expansion: `43.3 MB` for `21.7 MB` literals) + `21.59%` sentinel-tail turns | **Information-theoretically necessary** `~1` pseudo-random `psi` step per unique random hex/UUID char (unless `psi^k` built, which hits Pointer-Chase Conservation Law `L25`); `20.56%` idle tail is scheduling waste (ceiling `6.3 ms x1 < 9.80` bar) |
| `Program::emit` | 1 `u16` load + `widths[w]` load + `slots[0..256]` 16 B load (4 KiB = 12.5% of L1d) + 16 B overlapping store (`346.8 MB` written for `21.7 MB` output = **16× L1 store amp**) | **Representation-induced**, but branching on `w < 256` regresses `+9.1%` in `cfe-sim` due to mispredicts (`7,369 -> 13,747`) |

---

## 5. Coffee Lake OoO Simulation (`cfe-sim`, Wikidata block 73)

Block 73: `n = 899,979`, `m = 102,304`, `lit = 84,447` (`82.55%`), `short = 10,690` (`10.45%`), `long = 7,167` (`7.01%`), `bits = 17`.  
All 7 variants asserted exact byte-for-byte equality with `T` and exact block CRC32. Raw output: `ooo-sim-b73.txt`.  
Note: on block 73, `N=96` waste is `15.96%` (vs 233-block corpus mean `21.59%`), and `N=192` happens to take 319 vs 317 rounds (`16.48%` waste).

| Region | Variant | Default cycles | `flat=1` (L1) | `oracle=1` | Insts | Slots | IPC | Misp | L2 miss | ROB stall | Deliver stall |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | `chase_shipped` (`N=96`) | **604,302** | 393,276 | 584,092 | 1,226,988 | 1,444,348 | 2.03 | 1,107 | 37,252 | 814,572 | 130,089 |
| 2 | `chase_N192` | **622,888 (+3.1%)** | 416,893 | 596,860 | 1,281,377 | 1,496,248 | 2.06 | 1,478 | 37,468 | 796,694 | 172,155 |
| 3 | `chase_N384` | **649,747 (+7.5%)** | 431,006 | 618,560 | 1,308,141 | 1,498,233 | 2.01 | 1,954 | 41,030 | 836,700 | 221,263 |
| 4 | `chase_BAL96` (oracle) | **504,487 (-16.5%)** | 325,238 | 501,257 | 1,094,503 | 1,280,252 | 2.17 | 159 | 32,761 | 685,247 | 22,133 |
| 8 | `chase_skip_idle` | **916,817 (+51.7%)** | 901,802 | 884,432 | 2,846,451 | 2,905,763 | 3.10 | 1,469 | 35,661 | 106,807 | 646,336 |
| 5 | `spell_shipped` | **604,014** | 553,088 | 399,875 | 1,596,787 | 1,385,365 | 2.64 | 7,369 | 22,158 | 161 | 939,578 |
| 6 | `spell_no_lit_slot` | **659,187 (+9.1%)** | 613,650 | 314,532 | 1,305,996 | 1,076,741 | 1.98 | 13,747 | 21,844 | 4,353 | 1,553,120 |

Normalized to `m = 102,304`: `chase_shipped` = `5.91 cyc/visit` (`1.21 ns/visit` at 4.9 GHz, within 10% of the `1.10 ns/hop` i9 anchor).  
Critical contrast: **`chase` is ROB-full on dependent L2/L3 loads** (814.6k ROB stall slots, `-34.9%` at `flat=1`); **`spell` is frontend/mispredict-bound** (939.6k deliver stall slots, `-33.8%` at `oracle=1`, only `-8.4%` at `flat=1`).

---

## 6. `LIMIT` Sensitivity Sweep (Refutation)

| Corpus | `LIMIT` | `m` (`m/n`) | `lit/m` | `strips` | `thin_runs` | `long_w` |
|---|---:|---:|---:|---:|---:|---:|
| x1 (233) | 4 | 17,059,348 (8.14%) | 82.07% | 1,814,290 | 13,327,312 | 1,307,662 |
| x1 (233) | 8 | 20,390,399 (9.72%) | 82.09% | 1,285,931 | 13,855,671 | 1,472,420 |
| x1 (233) | 12 | 24,023,630 (11.46%) | 82.03% | 931,747 | 14,209,855 | 1,624,738 |
| x1 (233) | **16** | **26,567,581 (12.67%)** | **81.58%** | **755,015** | **14,386,587** | **1,708,133** |
| x1 (233) | 24 | 30,778,141 (14.68%) | 80.72% | 547,466 | 14,594,136 | 1,787,723 |
| x1 (233) | 32 | 33,853,392 (16.14%) | 80.34% | 437,886 | 14,703,716 | 1,802,914 |
| distinct (119) | 8 | 20,333,312 (18.99%) | 76.79% | 714,578 | 13,297,342 | 1,285,577 |
| distinct (119) | **16** | **24,017,439 (22.43%)** | **76.88%** | **401,186** | **13,610,734** | **1,254,119** |
| distinct (119) | 24 | 26,505,193 (24.75%) | 76.99% | 277,513 | 13,734,407 | 1,230,823 |

`LIMIT = 16 -> 8`: saves `+15.98 ms x1` (`6.18M × 2.17 ns` + `235.7k` LONGs + thin runs) vs costs `~-26.2 ms x1` (`+531k` strips in arena/elim/seal) -> **net `~-10.2 ms x1`**.  
`LIMIT = 16 -> 24`: saves `<= +11.5 ms x1` (at linear strip scaling) vs costs `~-10.0 ms x1` (`+4.21M` visits + `+79.6k` LONGs) plus `+72 KiB/blk` `edges[]` cliff pressure -> **net `~0..+1.5 ms x1` (sub-bar)**.

---

## 7. Scoped STOP & What Would Reopen This Investigation

- **Scoped STOP:** No genuinely new non-W1, non-STOP mechanism targeting literal visits clears the **9.80 ms x1 net** bar. On Wikidata, **46.7% of all `m` visits** are incompressible random UUIDv4 and SHA-1 hex strings (`H >= 4.0 b/B`), so copy/grammar/quotient/band-merging approaches hit a hard information-theoretic wall; representation-induced wastes (`16×` store amp in `emit`, `16×` iota amp in `front_ranks`, `20.6%` chase idle tail) are individually blocked by branch mispredicts or sub-bar ceilings (`<= 6.3 ms x1` even for an unreachable balanced-anchor oracle).
- **What would reopen:**
  1. A **branch-free** way to remove `slots[0..256]` + 16 B overshoot in `Program::emit` without raising `deliver` stalls (oracle ceiling on b73: `-21.3%` of spelling cycles; would need to compose with CSP or another finish cut to clear 9.80 ms x1).
  2. A **compact link representation** fitting the `319–524 KiB` `hex23` subset inside the 256 KiB L2 cache without shift/mask penalties (actively scoped under W1 `compressed-permutations-residency`, not duplicated here).
  3. Workloads without high-entropy UUID/SHA-1 payloads (where literal visits behave like `text-x8` rather than Wikidata).
