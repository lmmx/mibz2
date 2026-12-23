# Co-Designed Whole-Span Permutation Representations

*19 December 2026. Owner direction: ask whether an entirely new permutation representation, co-designed across its producer and consumer stages, could beat today's pipeline as a whole. Base commit `69fa1036` (`origin/master`, v0.5.33), anchored to the physical i9-10900K primitive table (`research/cost-map/results/i9-prices.json`, `#3759`), the measured `10t_par_fused` stage breakdown (`origin/evidence:par-fused-i9/run-20261219T211146Z.tar.gz`, PR `#3762`: **`109.08 ms`** whole decode = **`7.69 GB/s`** on Wikidata ×4), the Lean 4 conservation laws (`research/lean-bwt/LeanBwt/{Cost,FirstReturn,Elimination}.lean` and `#3768`'s `TwoStepSelection.lean`), and exact 233/233 Open Wikidata block censuses (`research/whole-span/`).*

---

## Executive Summary

1. **Unified permutation span (`pass1 + induction + wiring + chase_or_walk + spelling`) and `10t_par_fused` reproduction (§1):**
   Every inverse-BWT representation over a block of length $n$ with $m$ kept rows ($n - m$ removed rows) must pay four irreducible cost components constrained by the Lean conservation laws (`spelledLength_bwt`: spelled output $= n$; `tourLength_eq_totalWidth_of_singleCycle`: hops $H = m$ on a single cycle; `elimToWidth_removed_sum`: removed width $= n - m$):
   $$\mathrm{Span}(R) = C_{\mathrm{in}} + C_{\mathrm{elim}}(n - m) + C_{\mathrm{hop}}(m) + C_{\mathrm{emit}}(n).$$
   On the 233 Open Wikidata blocks (1×: $n = 209{,}697{,}662$, $m = 26{,}567{,}581 = 12.67\%$, $n - m = 183{,}130{,}081 = 87.33\%$, $r = 15{,}141{,}602$ maximal runs), today's `10t_par_fused` (PR `#3762`, `109.08 ms` wall, `1,081.27 ms` active CPU ×4, $\kappa = 0.100882$) spends **`694.66 ms` ×4 CPU (`70.08 ms` wall, `64.2%` of total active CPU)** inside the span, against `386.61 ms` ×4 CPU (`39.00 ms` wall) in the fixed surround (`magic_scan`, `huffman_scan`, `mtf_rle2`, L1 `settle_l1`, `fallback_bwt`, `rle1`, `crc`, `other_overhead`). Pricing Open from `atlas_primitives` reproduces the span at **`663.19 ms` (`0.955×` raw; `1.000×` after the `1.047×` 10-core vs 8-worker saturation factor)**. Today's span pays **`0.261 ns/rem`** pure elimination (**`0.519 ns/rem`** full constructor `pass1 + ind + wire`), **`2.958 ns/hop`** consumer (`1.433` chase + `1.525` spelling), and **`1,025.3 MB` (`4.89× n`)** memory traffic on recycled `10t_par_fused` buffers (`1,235.0 MB` / `5.89× n` on unpooled 1T).
   - **Code-audit catch (`POOLED_FROM = 64 KiB`):** `src/pooled/par_fused.rs` already preserves `out.len()` across recycled LIFO worker buffers (matching `#3678` dead-ends row 181), so `pass1`'s `out.resize(n + 16, 0)` zero-fill is already ~0 ms on `10t_par_fused` and must **not** be double-counted as a `-30.7 ms` saving on `10t_par_fused`.

2. **Primitive-price whole-span floors (§2):**
   Minimising $\mathrm{Span}$ analytically over the exact 233-block greedy run-width Pareto frontier $K_{\min}(m)$ gives four nested floors (×4 active CPU on 10 physical i9-10900K cores):
   - **`F0` (Silicon I/O only, 0 compute):** **`15.0 ms`** (`46.2×` below today; unreachable).
   - **`F1` (Hard primitive floor — 2 cyc/run scan, 13 cyc/strip 1-step elim, free R8 L1 hops at 2.71 cyc, 1.85 cyc word emit + AVX2 copy, 0 wiring):** **`122.6 ms`** at $w_{\mathrm{cut}} = 3$, $m^* = 14.06\text{M}$ (`51.4 ms` whole = `16.33 GB/s`; today sits **`5.66×` / `+572.0 ms`** above).
   - **`F2a` (Plausible co-designed floor with free R8 L1 hops, 15 ns/strip = 4× faster than Open):** **`258.8 ms`** at $w_{\mathrm{cut}} = 11$, $m^* = 22.38\text{M}$ (`65.1 ms` whole = `12.88 GB/s`; today sits **`2.68×` / `+435.8 ms`** above).
   - **`F2b` (Plausible co-designed floor without free R8, realistic BWT cache curve, 32 ns/strip):** **`385.3 ms`** at $w_{\mathrm{cut}} = 12$, $m^* = 23.20\text{M}$ (`77.9 ms` whole = `10.77 GB/s`; today sits **`1.80×` / `+309.4 ms`** above).
   - **`F3` (Fixed-algorithm Open microarch floor from `#3759`):** **`379.8 ms`** at $w_{\mathrm{cut}} = 16$, $m = 26.57\text{M}$ (`77.3 ms` whole = `10.85 GB/s`; today sits **`1.83×`** above).
   - **Key floor insight:** Even at a hypothetical 4× faster strip engine *and* free R8 tour-order cache hits (`F2a`), the optimal retained set only moves from $w_{\mathrm{cut}} = 16$ ($m = 26.57\text{M}$) to $w_{\mathrm{cut}} = 11$ ($m = 22.38\text{M}$), because **`52.9%` of retained rows (`14.06M`) sit inside `12.45M` runs of width 1–2 (`82.3%` of all runs!)**.

3. **Co-designed family pricing on all 233 Open blocks (§3 — 29 candidates across 5 families, priced constructor + consumer whole):**
   - **All run-granular representations lose badly (`1.9×–17×` slower than Open's span):**
     - Move structures (`c = 2, 4, 8`): `r' = 21.25M / 18.05M / 16.50M` (`W = 713 / 605 / 553 KiB`), `0.34–0.53` fast-forwards/step, `L2 = 28.0% / 12.9% / 8.1%` (16L), but **`H = n = 209.7M` hops (`7.9× m`)** → **`3,032–3,435 ms`** span (`2.18–2.43 GB/s`).
     - Multi-step move $\Psi^2 / \Psi^4 / \Psi^8$: intervals explode (`18.48M / 22.80M / 29.63M = 1.12× m`!) → **`3,214 / 5,118 / 11,903 ms`** span.
     - Hybrid thick-`WordIET` + $\Psi_m$ move structure: $\Psi_m$ has `14.35M` intervals (`0.540m`, mean run length `1.85`), taking `481 KiB` (`> 445 KiB` Open `links`!) → **`1,310 ms`** span.
     - Run-network series-reduced core: `18.48M` arcs, `88.89%` passthrough, leaving `1.68M` core vertices / `5.02M` core arcs covering **`107.46M` core rows (`51.24% n = 4.04× m`)** → **`2,222 ms`** span.
     - Full run-granular `WordIET` (`LIMIT = 0` / Cells DAG): `15.14M` initial nodes, `27.44M` steps (`10.2×` Open), `5.66 GB` flat tape → **`2,779 ms`** span.
     - FM-index wavelet tree (`H = n` at `5.20 ns/rank`): **`5,228 ms`** span.
   - **All consumer-shaped layouts lose or yield ~0 ms:**
     - Zero-cost structural `L`-order (`L1=87.18%, L2=32.18%`) and `HotCold` (`87.08% / 32.09%`): **`0.0 ms`** vs `R0` (`87.05% / 32.04%`).
     - `Pack3B-Top63` (`3 B/entry`, `L2` drops `32.04% → 18.76%` saving `-30 ms` chase): `13.95%` escape rate adds `+136 ms` wiring/branch/table cost → **`992 ms`** span.
     - Software cache-tiled chase (`P = 2` L2 tiles): **`42.64%`** cross-tile hops (`P = 4`: `60.94%`) add `+166 ms` queue overhead vs `-57 ms` L3 saving → **`803 ms`** span.
     - `ZeroEvac` (eliminating `evacuate_to_edges_u16`'s `16.3 MB` copy): directly measured in `flatq_kernel` at only **`0.60 ms` VM 1× (`~1.0 ms` ×4 i9 = `0.10 ms` wall)** — negligible.
   - **Alternative elimination order:** `LeftEnd WordIET` takes **`+8.0%` more steps (`2.90M` vs `2.68M`)** and **`+17.6%` more puts (`1.94M` vs `1.65M`)** than `RightEnd` (`708.7 ms` vs `694.7 ms`).
   - **The ONE winning co-designed representation family: `SplitMtf + BranchlessFlatQ-u16 + AVX2 FlatWire` (`F1b`):**
     Shipped `OutQ16` (`CHUNK = 1008`, `STRIDE = 2048 B`) exists solely because MTF emits total `counts[256]` instead of `thin_cnt[256]`, forcing Pass 1 to dynamically chunk queues across `346.0 KiB` mean (`592.0 KiB` max; **only `1/233` blocks fit in i9's `256 KiB` L2**). Co-designing the MTF → Pass 1 → Wiring boundary so MTF splits at `LIMIT = 16` directly (`thin_runs` + WordIET `strips` + exact `thin_cnt[256]` + `O(strips)` `mark`) eliminates `1.18M` `CAP = 127` continuation records, `take_thick`, `OutQ16`, `Slot8`, `push_slow`, `Spill`, and `NO_MARK` from Pass 1, shrinking the queue buffer inside `out` to **`230.7 KiB` mean (`185/233` blocks fit in i9's `256 KiB` L2!!)**.

4. **Exact 233/233 kernel, `src/` prototype (`--features split-flatq`), Lean status, and i9 verdict (§4):**
   - **Exact 233/233 producer kernel (`split_mtf_flatq_bench.rs`, 15 rotated rounds, exact shipped `CHUNK = 1008`):**
     - `SplitMtf + BranchlessFlatQ-u16 + FlatWire` passes **233/233 bit-for-bit exact** `counts`, `strips`, `mark`, and `edges`.
     - **JCC-32B:** `MTF 54.69 → 62.69 ms` (`+14.6%`), **`Pass 1 49.31 → 22.64 ms (-54.1%)`**, **`Wire 22.48 → 19.64 ms (-12.6%)`** → **Total `126.29 → 104.80 ms` (`0.830×`, `-17.0%`)**.
     - **Native+JCC-32B:** **`133.75 → 108.91 ms` (`0.814×`, `-18.6%`)**.
     - **Partial/add-on ablation (`ThinCntMtf + FlatQ-u16`):** **LOSES (`1.029× / 1.027×`)** — proving that true co-design (moving the `LIMIT = 16` split into MTF so MTF updates one count table and Pass 1 becomes zero-branch) is essential.
     - **Projected `10t_par_fused` whole-decode impact (conservative VM-scaled, before the `1/233 → 185/233` i9 L2 bonus):** **`-60.4 ms` ×4 CPU (`109.08 → 102.99 ms`, `7.69 → 8.14 GB/s`, `+5.9%` standalone; `96.33 ms` / `8.71 GB/s` composed with `V6b/BM8 + P6/PB6`)**.
   - **Lean elimination-form status:** `SplitMtf + BranchlessFlatQ-u16` preserves Open's exact `WordIET` elimination form (`LeanBwt.Cost.elimToWidth_represents`, `spelledLength_bwt`, `tourLength_eq_totalWidth_of_singleCycle`) with bit-for-bit identical thick strips, retained ranks, `mark`, and `edges`; no new elimination form was needed because every alternative elimination form lost whole-span.
   - **End-to-end `src/` prototype (`--features split-flatq`, off by default, zero default-build diff):** Built in `src/runs/split16.rs` + `src/open/flatq.rs` (B5-verified `unsafe`, `cargo check` zero warnings across all 4 feature combinations). Verified **100% bit-for-bit exact** on all 7 corpora (`wikidata`, `text`, `runs`, `pattern`, `onebyte`, `random`, `records`) across 1T & 4T and default & JCC-32B, and **6/6 exact `Error { kind, block, bit }` malformed parity**. On full `wikidata.bz2` (`431` blocks, `209.70 MB`) through real `par_fused::decode_into` (`10` interleaved alternating rounds, 2 MiB-L2 VM):
     - **`jcc32`:** `1T` **`415.98 → 394.66 ms` (`0.9548×` `[0.9373, 0.9727]`, `-4.52%`, 9/10 wins — `-21.32 ms`, matching the isolated kernel's `-21.49 ms` to `0.17 ms`!)**; `4T` **`117.46 → 111.33 ms` (`0.9595×` `[0.9321, 0.9876]`, `-4.05%`, 9/10 wins)**.
     - **`default`:** `1T` **`455.67 → 448.33 ms`** (`0.9796×`, 7/10 wins); `4T` median **`129.33 → 125.31 ms`** (gmean `1.0080×` `[0.9497, 1.0700]`, reflecting unaligned Skylake JCC-32B sensitivity).
     - **Guards:** `text` (`0.989×` default / `1.027×` jcc32) and `runs` (`1.059×` / `1.037×`, medians `1.80 → 1.82 ms` / `1.74 → 1.82 ms`) stay flat after bounding `raw_strips` reservation to `(m_syms + 4).min(MAX_STRIPS)`.
   - **Frozen i9 recipe (`bench-split-flatq-i9`):** Added in `.just/split-flatq-i9.just` + `research/whole-span/i9/{README.md,prediction.json,run.sh,score.py,validate.py}` (offline `validate.py` passing), ready for independent review and workstation queue admission on physical i9-10900K (where `FlatQ-u16`'s `230.7 KiB` footprint additionally unlocks `185/233` L2 residency vs `1/233` for `OutQ16`).

---

## 1. Unified Permutation Span Definition and `10t_par_fused` Reproduction

### 1.1 Conservation-Law-Constrained Span Functional

Let $L \in \Sigma^n$ be a block's BWT last column ($0 < n \le 900{,}000$), $\pi = \mathrm{LF}_L$ its backward permutation, $\psi = \Psi_L = \pi^{-1}$ its forward permutation, and $p \in [0, n)$ the primary index (`orig_ptr`). Any exact inverse-BWT representation chooses a kept subset $S \subseteq [0, n)$ with $p \in S$, cardinality $m = |S|$, and $n - m$ removed rows, inducing the first-return permutation $\psi_S = (\mathrm{firstReturn}\,\pi\,S)^{-1}$ and return words $w_S(x)$ (`LeanBwt.FirstReturn.{firstReturn,returnWord}`).

Three exact Lean 4 conservation laws (`research/lean-bwt/LeanBwt/Cost.lean`, verified to 0 residual across all 233 Open Wikidata blocks in `span_model.py`) bind every representation:

1. **Spelled-output conservation (`spelledLength_bwt`):** $\sum_{k=0}^{H-1} |w_S(\psi_S^k(p))| = n$ (for single-cycle blocks, $n = 209{,}697{,}662$ bytes across the 233 Open blocks).
2. **Hop-count conservation (`tourLength_eq_totalWidth_of_singleCycle`):** On a single-cycle BWT (and per-cycle period in general), the consumer executes exactly $H = m$ dependent transitions of $\psi_S$ ($m = 26{,}567{,}581 = 12.67\%$ of $n$ in Open).
3. **Eliminated-row conservation (`elimToWidth_removed_sum`, `elimToWidth_ofColumn_removed_sum`):** Removing $n - m$ rows ($183{,}130{,}081 = 87.33\%$ of $n$ in Open) requires the constructor to resolve every removed row's transition and word contribution (`elimToWidth_steps_eq_sum_cases`, `elimToWidth_piece_count`).

The **whole permutation span** — combining `pass1`, `induction`, `wiring`, `chase_or_walk`, and `spelling` (excluding the fixed surround `magic_scan`, `huffman_scan`, `mtf_rle2`, L1 `settle_l1`, `fallback_bwt`, `rle1`, `crc`, `other_overhead`, while explicitly tracking any $\Delta\mathrm{MTF}$ when a producer co-designs across the MTF boundary) — is therefore one unified cost:
$$\mathrm{Span}(R) = \underbrace{C_{\mathrm{in}}(R)}_{\text{pass1 + wiring}} + \underbrace{C_{\mathrm{elim}}(n - m)}_{\text{induction / contraction}} + \underbrace{C_{\mathrm{hop}}(m)}_{\text{chase}} + \underbrace{C_{\mathrm{emit}}(n, m)}_{\text{spelling}}.$$

### 1.2 Reproducing Measured `10t_par_fused` (PR `#3762`: `109.08 ms` = `7.69 GB/s`)

From `origin/evidence:par-fused-i9/run-20261219T211146Z.tar.gz` (`plan_comparison.json`, default build, Wikidata ×4 = `838,800,784 B`, 10 physical i9-10900K cores):
- **Measured whole decode:** **`109.081 ms`** (`7.690 GB/s`), active CPU = **`1,081.27 ms`**, tail efficiency `eff = 1.00882`, wall conversion $\kappa = \mathrm{eff}/10 = 0.100882$.
- **Fixed surround (outside span):** `magic_scan (24.21) + huffman_scan (139.34) + mtf_rle2 (129.09) + settle_l1 (79.69 at 0.095 ns/B) + fallback_bwt (0.86) + rle1 (0.54) + crc (0.10) + other_overhead (12.79)` = **`386.61 ms` ×4 CPU (`39.00 ms` wall, `35.8%` of CPU)**.
- **Measured permutation span:** **`694.66 ms` ×4 CPU (`70.08 ms` wall, `64.2%` of CPU)**.

| Span term / stage | Paper `10t_stream` (×4 ms) | Scaled ×`1.0475` (×4 ms) | Measured `10t_par_fused` (×4 ms) | Raw ratio | Unit rate (`10t_par_fused`) |
|---|---:|---:|---:|---:|---|
| `C_in`: `pass1` | `123.78` | `129.65` | **`133.63`** | `0.926×` | `2.05 ns / rec` (`0.182 ns / rem`) |
| `C_in`: `wiring` | `51.39` | `53.82` | **`55.32`** | `0.929×` | `0.521 ns / kept row` (`16.7 ns / band`) |
| `C_elim`: `induction` | `188.73` | `197.69` | **`191.39`** | `0.986×` | **`0.261 ns / removed row`** (`17.8 ns / step`) |
| `C_hop`: `chase_or_walk` ($H = m$) | `147.64` | `154.65` | **`152.29`** | `0.969×` | **`1.433 ns / hop`** (`L1=87.05%, L2=32.04%`) |
| `C_emit`: `spelling` ($L = n$, excl. `settle_l1`) | `151.65` | `158.84` | **`162.02`** | `0.936×` | **`1.525 ns / hop`** (`0.193 ns / output byte`) |
| **TOTAL PERMUTATION SPAN** | **`663.19`** | **`694.66`** | **`694.66`** | **`0.955×`** | **`0.519 ns/rem` full ctor; `2.958 ns/hop` cons** |

The raw `-4.5%` gap between `#3759`'s 8-worker `10t_stream` primitives (`663.19 ms`) and 10-core `10t_par_fused` (`694.66 ms`) is explained uniformly by 10 saturated cores sharing ring/L3 bandwidth vs 8 workers (`1.0475×` across all five stages; `1.006×` against `10t_stream`).

### 1.3 Span Memory-Pass Ledger (1× Wikidata = `209.70 MB`)

| Pass / structure | Direction | Bytes (1× MB) | Multiple of $n$ | Notes |
|---|---|---:|---:|---|
| Run records (`16.32M × 2 B`) | Read (`pass1`) | `32.64` | `0.156×` | Eliminated / shrunk by `SplitMtf` (`14.39M × 2 B = 28.77 MB`) |
| `out.resize(n + 16, 0)` zero-fill | Write (`pass1`) | `0.00` (`209.70` unpooled 1T) | `0.00×` (`1.00×` 1T) | **Audited:** `POOLED_FROM = 64 KiB` keeps `out.len()` hot on `10t_par_fused` (`#3678` row 181) |
| `OutQ16` rank queues (`26.57M × 2 B`) | Write + Read (`pass1`, `wire`) | `106.27` | `0.507×` | Spans `346 KiB`/blk (spills i9 L2 on `232/233` blks) vs `231 KiB` `FlatQ-u16` (`185/233` fit L2) |
| Thick strips (`755K × 12 B`) | Write + Read (`pass1`, `ind`) | `18.12` | `0.086×` | Same in `SplitMtf` |
| `WordIET` arena + flat tape (`1.80M × 16 B` + `32.91 MB`) | R/W (`induction`) | `123.51` | `0.589×` | L2-resident per block |
| Sealed bands (`828K × 8 B`) | Write + Read (`ind`, `wire`) | `13.25` | `0.063×` | Sequential stream |
| `edges[0..m]` (`26.57M × 4 B`) | Write (`wire`) + Rand Read (`chase`) | `212.54` | `1.014×` | `445 KiB`/blk mean (`32.04%` L2 miss on 8-lane chase) |
| Tour codes (`26.57M × 2 B`) + evac (`16.29M × 2 B`) | Write + Evac + Read (`chase`, `spell`) | `138.84` | `0.662×` | Evac copy (`32.57 MB` R+W) measured at only `0.60 ms` VM 1× |
| Long-word tape (`170.46 MB`) | Read (`spelling`) | `170.46` | `0.813×` | `81.3%` of block bytes spelled from `LONG` words (`> 16 B`) |
| Output buffer (`n` bytes) | Write (`spelling`) | `209.70` | `1.000×` | L1-tiled directly into `settle_l1` |
| **Total span traffic** | **All passes** | **`1,025.3` (`1,235.0` 1T)** | **`4.89× n` (`5.89× n` 1T)** | — |

---

## 2. Primitive-Price Whole-Span Floors and Gap Analysis

To bound the cheapest *any* co-designed representation could be on the i9-10900K (10 physical cores @ `4.881 GHz`), we extracted the exact 233-block run-width histogram (`research/whole-span/results/run-width-hist-233.tsv`):

| Run width bucket | Maximal runs | Share of $r$ | Rows | Share of $n$ | Share of Open $m$ |
|---|---:|---:|---:|---:|---:|
| $w = 1$ | `10,851,740` | `71.67%` | `10,851,740` | `5.17%` | `40.85%` |
| $w = 2$ | `1,601,666` | `10.58%` | `3,203,332` | `1.53%` | `12.06%` |
| $w = 3..4$ | `873,906` | `5.77%` | `3,004,268` | `1.43%` | `11.31%` |
| $w = 5..8$ | `528,359` | `3.49%` | `3,331,052` | `1.59%` | `12.54%` |
| $w = 9..16$ | `530,916` | `3.51%` | `6,177,182` | `2.95%` | `23.25%` |
| $w > 16$ (thick) | `755,015` | `4.99%` | `183,130,088` | `87.33%` | *(eliminated; 7 `p`-singletons kept)* |

Minimising $\mathrm{Span}(w_{\mathrm{cut}}) = 4 \cdot \big[ r \cdot c_{\mathrm{scan}} + K(w_{\mathrm{cut}}) \cdot c_{\mathrm{strip}} + (n - m) \cdot 0.18 c_{\mathrm{copy32}} + m \cdot c_{\mathrm{wire}} + m \cdot c_{\mathrm{hop}}(m) + m \cdot c_{\mathrm{emit\_word}} + n \cdot c_{\mathrm{copy32}} \big]$ over all greedy run-width cutoffs $w_{\mathrm{cut}} \in [0, 10^6]$ yields five nested floors:

| Floor | Explicit Assumptions (10T @ `4.881 GHz`) | Opt $w_{\mathrm{cut}}$ | Opt $m^*$ (M) | Floor Span (×4 ms) | Gap vs Today (`694.7 ms`) | Implied Whole Decode |
|---|---|---:|---:|---:|---:|---|
| **`F0` Silicon I/O only** | 0 ns compute; L1/L2 record scan (`0.006 ns/B`) + AVX2 32B output write (`0.017 ns/B`) | `0` | `0.00` | **`15.0`** | `+679.6 ms` (`46.18×`) | `40.5 ms` (`20.70 GB/s`) |
| **`F1` Hard primitive floor** | `2 cyc/run` scan (`0.41 ns`), `13 cyc/strip` 1-step elim (`2.66 ns`), **free R8 L1 hops** (`2.71 cyc = 0.555 ns`), `1.85 cyc` emit (`0.38 ns`) + `0.017 ns/B` copy, `0` wire | `3` | `14.06` | **`122.6`** | `+572.0 ms` (`5.66×`) | `51.4 ms` (`16.33 GB/s`) |
| **`F2a` Co-designed + free R8** | Calibrated `pass1_thin_run` (`0.86 ns`), **4× faster strip engine** (`15 ns/strip`), **free R8 L1 hops** (`0.67 ns`), calibrated `word_copy_le16` (`0.52 ns`) + `wire_row` (`0.214 ns`) | `11` | `22.38` | **`258.8`** | `+435.8 ms` (`2.68×`) | `65.1 ms` (`12.88 GB/s`) |
| **`F2b` Co-designed (realistic cache)** | Same as `F2a`, but realistic BWT-order set-associative cache curve (`hop_ns_bwt_order(m)`) and `V6+BM8`-class strip engine (`32 ns/strip`) | `12` | `23.20` | **`385.3`** | `+309.4 ms` (`1.80×`) | `77.9 ms` (`10.77 GB/s`) |
| **`F3` Open fixed-algo floor (`#3759`)** | Exact `#3759` microarchitectural RThroughput floor on fixed Open (`LIMIT = 16`, excl. `settle_l1` floor `37.55 ms`) | `16` | `26.57` | **`379.8`** | `+314.8 ms` (`1.83×`) | `77.3 ms` (`10.85 GB/s`) |

**What the floors prove:**
1. **Why 10 GB/s does NOT require abandoning `LIMIT ≈ 12–16`:** Reaching `10.0 GB/s` (`83.88 ms` wall on Wikidata ×4, `831.5 ms` active CPU) requires cutting **`249.8 ms` ×4 CPU** from today's `1,081.3 ms`. Even `F2b` (`385.3 ms` span → `77.9 ms` / `10.77 GB/s`) and `F3` (`379.8 ms` span → `77.3 ms` / `10.85 GB/s`) sit cleanly **beyond 10 GB/s** without touching the `386.6 ms` fixed surround.
2. **Why `w = 1..2` runs form a steep Pareto cliff:** Eliminating runs below $w = 11$ pulls in millions of strips (`1.08M` at $w_{\mathrm{cut}} = 11$ vs `2.69M` at $w_{\mathrm{cut}} = 3$ vs `15.14M` at $w_{\mathrm{cut}} = 0$). Unless an elimination primitive runs at `< 3 ns/strip` (`F1`), the optimal kept set stays at $m^* \approx 22\text{–}26.6\text{M}$ (`LIMIT ≈ 11–16`).
3. **Where today's `309–315 ms` gap above `F2b`/`F3` actually lives:** Almost evenly split between **producer overhead** (`pass1` `133.6` vs `52.1` floor = `+81.5 ms`; `wiring` `55.3` vs `19.9` = `+35.4 ms`; `induction` `191.4` vs `100–130` = `+61–91 ms`) and **consumer overhead** (`chase` `152.3` vs `99–120` = `+32–53 ms`; `spelling` `162.0` vs `62–88` = `+74–100 ms`).

---

## 3. Co-Designed Family Enumeration and Whole-Span Pricing (233 Open Blocks)

All 29 candidates below are priced **whole** (`constructor + consumer + ΔMTF`) on the exact 233 Open Wikidata blocks (`research/whole-span/span_model.py`, backed by `census-harness` TSVs), anchored to measured `10t_par_fused` (`109.08 ms` = `7.69 GB/s`, fixed surround `386.61 ms`, $\kappa = 0.100882$). Candidates marked `*` are non-realizable oracle ceilings.

| Family | Candidate | $m$ (M) | Ctor ×4 (ms) | Cons ×4 (ms) | Span + $\Delta$MTF (ms) | `10t_par_fused` Wall (ms) | GB/s | Verdict / Mechanism |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `F4-AltElim` | `*F4f: 2-Step Literal Oracle (0-cost, #3768)` | `16.45` | `356.3` | `205.3` | `561.7` | `95.66` | `8.77` | *ORACLE ceiling (`-38.1% m`)* |
| **`F1-Fused`** | **`F1e: SplitMtf+FlatQ-u16 + V6b/BM8 + P6/PB6`** | **`26.57`** | **`269.4`** | **`280.0`** | **`568.3`** | **`96.33`** | **`8.71`** | **WIN: Co-designed producer + `#3772` microarch** |
| `F4-AltElim` | `F4b: CoDesigned SplitFlatQ+V6BM8+P6 (LIMIT=12)` | `24.02` | `307.6` | `248.7` | `576.4` | `97.15` | `8.63` | Behind `LIMIT=16` (`+8.1 ms` ×4) |
| `F3-Layout` | `*F3f: R8 Oracle Tour Order (0-cost ceiling)` | `26.57` | `380.3` | `223.5` | `603.9` | `99.92` | `8.39` | *ORACLE ceiling (free cycle order)* |
| `F4-AltElim` | `F4b: CoDesigned SplitFlatQ+V6BM8+P6 (LIMIT=8)` | `20.39` | `381.8` | `205.4` | `609.4` | `100.48` | `8.35` | Behind `LIMIT=16` (`+41.1 ms` ×4) |
| `F0-Ref` | `Open-Microarch (V6b+BM8+P6+PB6, fixed repr)` | `26.57` | `348.6` | `280.0` | `628.7` | `102.42` | `8.19` | Microarch reference (same repr) |
| **`F1-Fused`** | **`F1b: SplitMtf + BranchlessFlatQ-u16 (kernel)`** | **`26.57`** | **`301.1`** | **`314.3`** | **`634.3`** | **`102.99`** | **`8.14`** | **WIN (standalone, `-60.4 ms` ×4 BEFORE i9 L2 win!)** |
| `F1-Fused` | `F1c: SplitMtf + BranchlessFlatQ-u32 (kernel)` | `26.57` | `313.6` | `314.3` | `649.8` | `104.55` | `8.02` | Dominated by `FlatQ-u16` (`461 KiB` spills i9 L2) |
| `F1-Fused` | `F1a: FusedMtfOutQ (mtf-fold, keeps OutQ16)` | `26.57` | `340.3` | `314.3` | `664.7` | `106.05` | `7.91` | Keeps `346 KiB` L3-spilling `OutQ16` |
| `F4-AltElim` | `F4g: 2-Step Literal + W3 Scatter Floor (#3768)` | `16.45` | `481.3` | `205.3` | `686.7` | `108.27` | `7.75` | Killed by W3 scatter (`+125 ms` ×4) |
| `F3-Layout` | `F3e: ZeroEvac Tour Scratch (kernel meas)` | `26.57` | `380.3` | `313.3` | `693.7` | `108.98` | `7.70` | Negligible (`0.60 ms` VM 1× ≈ `1.0 ms` ×4 i9) |
| **`F0-Base`** | **`Open-Shipped (LIMIT=16, 10t_par_fused meas)`** | **`26.57`** | **`380.3`** | **`314.3`** | **`694.7`** | **`109.08`** | **`7.69`** | **MEASURED BASELINE (PR `#3762`)** |
| `F3-Layout` | `F3b: Hot/Cold Split Links (non-lit first)` | `26.57` | `380.3` | `314.4` | `694.8` | `109.09` | `7.69` | `L1=87.08%, L2=32.09%` (0 gain) |
| `F3-Layout` | `F3a: L-Order Links (zero-cost structural)` | `26.57` | `380.3` | `314.7` | `695.0` | `109.12` | `7.69` | `L1=87.18%, L2=32.18%` (0 gain) |
| `F1-Fused` | `F1d: ThinCntMtf + FlatQ-u16 (partial ablation)` | `26.57` | `359.3` | `314.3` | `699.2` | `109.54` | `7.66` | **LOSES (`+4.6 ms` ×4)**: 2-array MTF + branchy Pass 1 |
| `F4-AltElim` | `F4a: LeftEnd WordIET (mirrored elimination)` | `26.57` | `394.3` | `314.3` | `708.7` | `110.49` | `7.59` | `+8.0%` steps, `+17.6%` puts vs RightEnd |
| `F3-Layout` | `F3d: Software Cache-Tiled Chase (P=2 L2 tiles)` | `26.57` | `380.3` | `422.7` | `803.0` | `120.01` | `6.99` | `42.64%` cross-tile queue (`+166 ms > -57 ms`) |
| `F3-Layout` | `F3c: Pack3B-Top63 Links (18b+6b, 13.95% esc)` | `26.57` | `576.0` | `415.8` | `991.9` | `139.06` | `6.03` | `L2=18.8%` (`-30 ms`) crushed by `+136 ms` escapes |
| `F4-AltElim` | `F4e: BandBipartite v9 nat (online #3763)` | `8.90` | `940.0` | `154.0` | `1,094.0` | `149.37` | `5.62` | Constructor `940 ms` swamps consumer |
| `F2-RunGran` | `F2c: Hybrid Thick-WordIET + Psi_m MoveStruct` | `26.57` | `836.1` | `473.7` | `1,309.9` | `171.14` | `4.90` | `14.35M` iv (`481 KiB > 445 KiB` Open links!) |
| `F4-AltElim` | `F4d: SparseAnchor top-3gram v5e (online #3763)` | `5.69` | `1,460.0` | `116.0` | `1,576.0` | `197.99` | `4.24` | Constructor `1,460 ms` swamps consumer |
| `F2-RunGran` | `F2d: RunNetwork Series-Reduced Core (m=107.5M)` | `107.46` | `929.3` | `1,292.2` | `2,221.5` | `263.12` | `3.19` | `51.24% n` core rows (`4.04× m`) |
| `F2-RunGran` | `F2e: FullRun WordIET (LIMIT=0 / Cells DAG)` | `0.00` | `2,383.8` | `395.4` | `2,779.2` | `319.37` | `2.63` | `27.44M` steps (`10.2×` Open), `1.0 MiB` L3 arena |
| `F2-RunGran` | `F2a: MoveStruct (c=8, r'=16.5M, H=n)` | `209.70` | `674.9` | `2,356.6` | `3,031.5` | `344.82` | `2.43` | `H = n = 209.7M` (`7.9× m`), `0.53 ff/step` |
| `F2-RunGran` | `F2a: MoveStruct (c=4, r'=18.0M, H=n)` | `209.70` | `713.8` | `2,403.3` | `3,117.0` | `353.46` | `2.37` | `W = 605 KiB`, `0.41 ff/step`, `L2 = 12.9%` |
| `F2-RunGran` | `F2b: MultiStep Move Psi^2 (iv=18.5M, H=n/2)` | `104.85` | `1,653.6` | `1,560.5` | `3,214.1` | `363.25` | `2.31` | `18.48M` iv (`774 KiB`), `H = 104.8M` |
| `F2-RunGran` | `F2a: MoveStruct (c=2, r'=21.3M, H=n)` | `209.70` | `794.4` | `2,640.6` | `3,434.9` | `385.53` | `2.18` | `W = 713 KiB`, `0.34 ff/step`, `L2 = 28.0%` |
| `F2-RunGran` | `F2b: MultiStep Move Psi^4 (iv=22.8M, H=n/4)` | `52.42` | `4,272.0` | `845.6` | `5,117.6` | `555.28` | `1.51` | `22.80M` iv (`1.15 MiB`), `k-1` merges |
| `F4-AltElim` | `F4c: FM-Index Wavelet-Tree Backward LF (H=n)` | `209.70` | `527.2` | `4,700.5` | `5,227.6` | `566.38` | `1.48` | `5.20 ns/rank × 209.7M` |
| `F2-RunGran` | `F2b: MultiStep Move Psi^8 (iv=29.6M, H=n/8)` | `26.21` | `11,434.9` | `468.3` | `11,903.3` | `1,239.83` | `0.68` | `29.63M` iv (`> m`!), `2.0 MiB` table |

### 3.1 Why Every Non-Open Family Fails Whole-Span

1. **Run-granular move structures (`F2a`, `F2b`, `F2c`) hit the $H = n$ vs interval-explosion wall:**
   In Nishimoto–Tabei's move structure (and `docs/site/blog/2026-11-08-inverse-bwt-navigation.md`), representing $\Psi$ directly over the $r = 15.14\text{M}$ runs keeps the table compact (`553–713 KiB` at 8 B/entry), but every step still emits only **1 byte** (`H = n = 209.70M = 7.89×` Open's hops) while paying 2.5× more ALU + fast-forward instructions (`0.34–0.53` fast-forwards/step). Trying to reduce hops by composing $\Psi^k$ explodes the interval count (`18.48M` at $k=2$, `22.80M` at $k=4$, **`29.63M > m`** at $k=8$!) because run boundaries shatter on composition. Even the hybrid (`F2c`) applying a move structure only *after* Open's thick `WordIET` finds **`14.35M` intervals of $\Psi_m$** (mean run length only `1.85` rows!), so an 8 B move table (`481 KiB`) is **larger** than Open's direct 4 B `edges` array (`445 KiB`) while adding fast-forward overhead!
2. **Run-network series reduction (`F2d`) cannot collapse high-degree hubs:**
   Across all 233 Open blocks, `88.89%` (`13.46M / 15.14M`) of runs are degree-1 passthrough vertices, yet the remaining `1.68M` branching core vertices hold **`107.46M` rows (`51.24%` of $n$, `4.04×` Open's $m$)** — because wide thick runs split into multiple target runs and therefore have out-degree $> 1$, refusing series reduction. Open's `WordIET` succeeds precisely because it eliminates wide *branching* runs via interval-exchange splitting rather than graph series reduction.
3. **Consumer-shaped layouts (`F3a`–`F3d`) hit the BWT cycle-randomness wall:**
   Every structural re-indexing available *by construction* (`L`-order, `HotCold` non-literals-first) yields **`0.0 pp`** L1/L2 miss reduction vs `F`-order `R0` (`87.05% / 32.04%`), because `R8`'s L1 locality requires knowing the cycle order before walking the cycle (the exact single-use BWT obstruction). Compressing links to 3 B/entry (`Pack3B-Top63`) cuts L2 misses (`32.04% → 18.76%`, `-30 ms`), but the `884.5` mean distinct words/block (max `1,550`) leave a `13.95%` escape rate whose wiring + branch + table lookup penalty (`+136 ms`) swamps the cache win by `4.5×`. Software cache-tiling into $P = 2$ L2-resident tiles suffers `42.64%` cross-tile transitions (`60.94%` at $P = 4$), costing `+166 ms` in cross-tile queues to save `-57 ms` in L3 misses.
4. **Why `SplitMtf + BranchlessFlatQ-u16` (`F1b`) uniquely wins:**
   It attacks the **only** large producer-consumer boundary cost in Open that is *not* bounded by the Lean conservation laws or BWT cycle randomness: the **`OutQ16` dynamic chunking tax**. Because MTF currently emits `CAP = 127` records and total `counts[256]`, Pass 1 does not know `thin_cnt[a]` in advance and must dynamically allocate 2 KiB chunks (`346.0 KiB` mean, spilling i9's 256 KiB L2 on `232/233` blocks), check chunk bounds, merge `1.18M` continuation records in `take_thick`, check `orig_ptr`, and step linked chunks during wiring. Co-designing MTF + Pass 1 + Wiring removes that entire intermediate layer.

---

## 4. Exact 233/233 Kernels, `src/` Prototype (`split-flatq`), and Verdict

### 4.1 Isolated & End-to-End 233/233 Producer Micro-Kernels

All kernels were verified **233/233 bit-for-bit identical** (`counts`, `strips`, `mark`, and final `edges[0..m]`) on `corpora/wikidata.bz2` and timed over 15 Williams-rotated rounds (median ms, 1× = `209.70 MB`) on the 4-vCPU Intel Xeon VM (`2 MiB` L2 — note that physical i9-10900K has a `256 KiB` L2, where `FlatQ-u16`'s `230.7 KiB` footprint fits on **`185/233` blocks** vs **`1/233`** for `OutQ16`'s `346.0 KiB`!).

#### A. Isolated Pass 1 + Wiring (`flatq_kernel.rs`) and `ZeroEvac` measurement

- `OutQ16 (CHUNK=512)` vs `FlatQ-u16` vs `FlatQ-u32`:
  - **Default:** `OutQ16 81.03 ms` → **`FlatQ-u16 63.60 ms (-21.5%)`**, `FlatQ-u32 73.57 ms (-9.2%)`.
  - **Native:** `OutQ16 86.81 ms` → `FlatQ-u16 75.22 ms (-13.4%)`, **`FlatQ-u32 61.83 ms (-28.8%)`**.
- **`ZeroEvac` (`evacuate_to_edges_u16` copying `16.29M × 2 B = 32.57 MB`):** measured **`0.60 ms`** VM 1× (`~1.0 ms` ×4 i9 = `0.10 ms` wall) — retired as negligible.

#### B. End-to-End Producer (`MTF + Pass 1 + Wiring`, `split_mtf_flatq_bench.rs`, exact shipped `CHUNK = 1008, STRIDE = 2048 B`)

| Build | Arm | MTF (ms) | Pass 1 (ms) | Wire (ms) | **Total (ms)** | **vs Shipped** |
|---|---|---:|---:|---:|---:|---:|
| **`JCC-32B`** | `Arm 0: Shipped (MTF + OutQ16 + Wire)` | `54.69` | `49.31` | `22.48` | **`126.29`** | `1.000× (+0.0%)` |
| **`JCC-32B`** | **`Arm 1: SplitMtf + FlatQ-u16 + Wire`** | `62.69` | **`22.64`** | **`19.64`** | **`104.80`** | **`0.830× (-17.0%)`** |
| **`JCC-32B`** | `Arm 2: SplitMtf + FlatQ-u32 + Wire` | `63.94` | `28.57` | `18.21` | `111.39` | `0.882× (-11.8%)` |
| **`JCC-32B`** | `Arm 3: ThinCntMtf + FlatQ-u16 + Wire` *(partial ablation)* | `65.50` | `44.12` | `19.66` | `129.95` | `1.029× (+2.9%)` |
| **`Native+JCC32B`** | `Arm 0: Shipped (MTF + OutQ16 + Wire)` | `59.48` | `52.68` | `22.26` | **`133.75`** | `1.000× (+0.0%)` |
| **`Native+JCC32B`** | **`Arm 1: SplitMtf + FlatQ-u16 + Wire`** | `65.58` | **`23.09`** | **`20.00`** | **`108.91`** | **`0.814× (-18.6%)`** |
| **`Native+JCC32B`** | `Arm 2: SplitMtf + FlatQ-u32 + Wire` | `65.24` | `27.86` | `17.47` | `110.83` | `0.829× (-17.1%)` |
| **`Native+JCC32B`** | `Arm 3: ThinCntMtf + FlatQ-u16 + Wire` *(partial ablation)* | `71.99` | `45.37` | `19.77` | `137.40` | `1.027× (+2.7%)` |
| `Default` *(unaligned)* | `Arm 0: Shipped (MTF + OutQ16 + Wire)` | `53.94` | `50.55` | `23.19` | `127.73` | `1.000× (+0.0%)` |
| `Default` *(unaligned)* | `Arm 1: SplitMtf + FlatQ-u16 + Wire` *(+23 ms JCC erratum)* | `86.04` | `22.28` | `21.60` | `129.76` | `1.016× (+1.6%)` |
| `Default` *(unaligned)* | `Arm 3: ThinCntMtf + FlatQ-u16 + Wire` | `65.37` | `43.15` | `21.77` | `130.76` | `1.024× (+2.4%)` |

**Three key conclusions from the 4-arm kernel:**
1. **`Pass 1` collapses `-54.1%` to `-56.2%` across every build** (`49.31 → 22.64 ms` JCC-32B; `52.68 → 23.09 ms` Native+JCC32B; `50.55 → 22.28 ms` Default) once `OutQ16`, `take_thick`, `push_slow`, `Spill`, and `NO_MARK` are eliminated.
2. **Partial co-design (`Arm 3: ThinCntMtf`) fails (`+2.4%..+2.9%`):** keeping both `counts[256]` and `thin_cnt[256]` in MTF costs `+10.8 ms` while leaving `if w <= 16` + `take_thick` in Pass 1 recovers only `-5.2 ms`. Only **full boundary co-design (`Arm 1: SplitMtf + BranchlessFlatQ-u16`)** wins (`-17.0%` JCC-32B, `-18.6%` Native+JCC32B).
3. **JCC-32B sensitivity on `SplitMtf` must be watched on `default` builds:** In the standalone micro-kernel's unaligned `default` build, `mtf_split16_avx2` landed on a 32-byte Skylake JCC boundary (`62.69 → 86.04 ms`, `+23.4 ms`, the same erratum that hit `mtf_shipped_avx2` at `74.27 ms` in an earlier layout), confirming why full `src/` prototype measurements must check both `default` and `jcc32`.

### 4.2 Lean 4 Elimination-Form Status

No new elimination form beats Open's existing `RightEnd WordIET` (`LIMIT = 16`): every alternative elimination form (`MoveStruct`, $\Psi^k$, hybrid $\Psi_m$, `RunNetwork`, `LIMIT = 0` `Cells`, `LeftEnd WordIET`, FM-index, sparse-anchor `top-3gram`, `BandBipartite`, and 2-step literal contraction) loses whole-span (§3). `SplitMtf + BranchlessFlatQ-u16` implements the **exact existing Lean-proved `WordIET` elimination form** (`LeanBwt.Cost.elimToWidth_represents`, `spelledLength_bwt`, `tourLength_eq_totalWidth_of_singleCycle`), relying solely on the partition & rank identity:
- Partitioning maximal runs of $L$ into thin runs ($w \le 16$) and thick strips ($w > 16$), with an optional singleton split at $p \in [s_{\mathrm{from}}, s_{\mathrm{from}} + w)$, preserves $\mathrm{count}_c(L) = \mathrm{thin\_cnt}[c] + \mathrm{thick\_rows}[c]$, exact strip relative destination $\mathrm{to\_rel}(s) = \mathrm{thin\_before}(s, c) + \mathbf{1}[p\text{ split in }c\text{ before }s] + \mathrm{thick\_before}(s, c)$, and exact retained primary rank $\mathrm{mark}(p) = p - \sum_{s_{\mathrm{from}} + w(s) \le p} w(s)$ (or $s_{\mathrm{from}} - \sum_{s'_{\mathrm{from}} < s_{\mathrm{from}}} w(s')$ when $p$ lies in thick strip $s$).
- All four identities are empirically verified bit-for-bit across all 233/233 Open Wikidata blocks (`counts`, `strips`, `mark`, and `edges`).

### 4.3 End-to-End `src/` Prototype (`--features split-flatq`)

We prototyped `SplitMtf + BranchlessFlatQ-u16` cleanly behind a non-default Cargo feature (`split-flatq = ["out-scratch-flat"]` in `Cargo.toml`, zero edits to any default-build line):
- [`src/runs/split16.rs`](../../src/runs/split16.rs): AVX2 `front_split16_avx2` splitting maximal runs at `LIMIT = 16` directly into `thin_runs: Vec<u16>` and `raw_strips: Vec<RawStrip>` (bounded reservation `(m_syms + 4).min(MAX_STRIPS)`), followed by an `O(strips)` post-loop computing exact `thin_cnt[256]`, `thick_rows[256]`, `thick[256]`, `WordIET` 3-word `[from, to_rel, (w << 8) | c]` strips (with exact `+1` `thin_before` adjustment after an `orig_ptr` split), exact `mark`, and exact `records_equiv` for `OpenCells::cap`. Any non-Open (`!sym_open_compact` excludes 100% of `text`/`random`/`records` before MTF), non-injective, non-AVX2, or capped block returns `Ok(None)` without taking `b.syms` and falls straight through to shipped `runs::front_compact`.
- [`src/open/flatq.rs`](../../src/open/flatq.rs): Zero-branch AVX2 `pass1_branchless_u16_avx2` laying `FlatQ16` directly inside the front of `out[..used_bytes]` (`230.7 KiB` mean vs `346.0 KiB` for `OutQ16`, leaving a larger dead tail `out[used_bytes..]` for unchanged `induced_out_scratch_flat`) and contiguous AVX2 `wire_fwd_flatq_u16_avx2` feeding unchanged `out_tail_tour::try_walk_settle`.
- **B5 Safety:** All `unsafe` blocks are restricted to the two x86_64 AVX2 modules (`src/runs/split16.rs` and `src/open/flatq.rs`), with runtime ISA checks (`avx2, bmi1, bmi2, lzcnt, popcnt`) enforced *before* entering `#[target_feature]` functions, explicit `strip_end` / `used_bytes <= out.len()` bounds proofs, unaligned AVX2/scalar loads and stores, and safe fallback on tiny `< 8 KiB` blocks or rare `RetryFromRuns` events (`materialize_cap127`).

#### End-to-End Verification & Interleaved Paired A/B (`research/whole-span/bench_e2e_split_flatq.py`, 10 rotated rounds, 4-vCPU Xeon VM with 2 MiB L2)

- **Exactness:** **14/14 pass** (`wikidata` `209,700,196 B`, `text`, `runs`, `pattern`, `onebyte`, `random`, `records` × `default` & `jcc32`, both `1T` and `4T` bit-for-bit identical to `mibz2::decode`).
- **Malformed parity:** **6/6 pass** (`control_run3_bad_crc`, `direct_run30`, `direct_run70`, `run30_cross_word`, `run30_in_word`, `run30_lead`: identical `Error { kind, block, bit }`).
- **Full unit test suite:** `cargo test --release --lib --features par-fused,split-flatq` — all unit tests pass; `cargo check` zero warnings across `default`, `--features split-flatq`, `--features par-fused,split-flatq`, and `--no-default-features --features split-flatq`.

| Build | Workload (`par_fused::decode_into`) | Base med (ms) | Cand med (ms) | Paired Gmean `[95% CI]` | $\Delta\%$ | Wins |
|---|---|---:|---:|---|---:|---:|
| **`jcc32`** | **`wikidata` 1T** (`431` blks, `209.70 MB`) | `415.98` | **`394.66`** | **`0.9548×` `[0.9373, 0.9727]`** | **`-4.52%`** | **9/10** |
| **`jcc32`** | **`wikidata` 4T** (`431` blks, `209.70 MB`) | `117.46` | **`111.33`** | **`0.9595×` `[0.9321, 0.9876]`** | **`-4.05%`** | **9/10** |
| `jcc32` | `text` 4T (`7.94 MB`) | `23.05` | `23.60` | `1.0269×` `[0.9707, 1.0863]` | `+2.69%` | 5/10 |
| `jcc32` | `runs` 4T (`2.50 MB`) | `1.74` | `1.82` | `1.0368×` `[0.8826, 1.2179]` | `+3.68%` | 5/10 |
| `default` | `wikidata` 1T (`431` blks, `209.70 MB`) | `455.67` | `448.33` | `0.9796×` `[0.9540, 1.0060]` | `-2.04%` | 7/10 |
| `default` | `wikidata` 4T (`431` blks, `209.70 MB`) | `129.33` | `125.31` | `1.0080×` `[0.9497, 1.0700]` | `+0.80%` | 5/10 |
| `default` | `text` 4T (`7.94 MB`) | `23.81` | `23.60` | `0.9890×` `[0.8865, 1.1034]` | `-1.10%` | 6/10 |
| `default` | `runs` 4T (`2.50 MB`) | `1.80` | `1.82` | `1.0591×` `[0.7454, 1.5048]` | `+5.91%` | 3/10 |

**Transfer verification:** On `jcc32` `wikidata` 1T, real `par_fused::decode_into` drops **`-21.32 ms` (`415.98 → 394.66 ms`)**, matching the isolated 233-block producer kernel's **`-21.49 ms` (`126.29 → 104.80 ms`)** to `0.17 ms` (`99.2%` transfer). On the physical i9-10900K (`256 KiB` L2 vs this VM's `2 MiB` L2), `FlatQ-u16`'s `230.7 KiB` footprint fits inside L2 on **`185/233` blocks** vs **`1/233`** for `OutQ16` (`346.0 KiB`), so physical i9 measurement is the decisive next step — and must explicitly verify both `default` and `jcc32` builds given the unaligned JCC-32B sensitivity observed in `default`.

### 4.4 Frozen i9 Recipe (`bench-split-flatq-i9`)

Prepared and offline-validated (`python3 research/whole-span/i9/validate.py` → `OK`):
- Recipe registration: [`.just/split-flatq-i9.just`](../../.just/split-flatq-i9.just) (imported in [`Justfile`](../../Justfile)), `expect=20m`.
- Harness & frozen decision rule: [`research/whole-span/i9/{README.md,prediction.json,run.sh,score.py,validate.py}`](../../research/whole-span/i9/README.md).
- Frozen prediction (`10t_par_fused`, Wikidata ×4 = `838.80 MB`): **`109.08 → 102.99 ms` (`8.14 GB/s`, `0.944×`)** conservative VM-scaled, **`100.5–102.5 ms` (`8.18–8.35 GB/s`, `0.921–0.940×`)** with i9 `256 KiB` L2 residency.
- Frozen gate: `CONFIRM` iff exactness + malformed parity 100% pass, Wikidata ×4 `10T` `cand/base <= 0.965` with 95% CI upper bound `<= 0.985` in **both** `default` and `jcc32`, guards `<= 1.03×`, RSS `<= 1.05×`.
- Queue status: per `frontier/OPERATIONS.md` ("Concurrent workstation submissions"), `bench/workstation-queue.txt` admission requires an independent PR review and green CI before setting `ready/bench-split-flatq-i9`. This branch carries the complete prototype, journal, and frozen validated recipe ready for review and queue admission.

---

## 5. Reproduction Commands

```bash
# 1. 233-block combinatorial census (runs, Psi^k, move structures, run network, elim orders, layouts)
cargo run --release --manifest-path research/whole-span/census-harness/Cargo.toml --bin whole-span-census
cargo run --release --manifest-path research/whole-span/census-harness/Cargo.toml --bin extra_census

# 2. Unified span model, primitive floors F0..F3, and 29-candidate whole-span pricing
python3 research/whole-span/span_model.py

# 3. Exact 233/233 producer micro-kernels (OutQ16 CHUNK=1008 vs SplitMtf+FlatQ-u16/u32 vs ThinCntMtf)
RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries" \
  cargo run --release --manifest-path research/whole-span/census-harness/Cargo.toml --bin split_mtf_flatq_bench

# 4. End-to-end src/ prototype exactness (7 corpora), malformed parity (6 fixtures), and paired A/B
python3 research/whole-span/bench_e2e_split_flatq.py
cargo test --release --lib --features par-fused,split-flatq

# 5. Offline validation of frozen i9 recipe
python3 research/whole-span/i9/validate.py
```

