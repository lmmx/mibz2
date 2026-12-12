# Width-Ordered Closure at Budget One

*Investigation: `grothendieckian-synthesis--width-ordered-budget-one-closure` · Frozen plan before implementation and timing.*

## 1. Frozen Question

1. **Mathematical invariant:** In the equal-width five-gap connection game (`de3b61ac`, `46060d87`), prove or refute that a budget-one join (smoothing a full match of width $w$, or contracting a maximal chain of width $w$) can expose new budget-one cuts only at strictly smaller widths $w' < w$, splitting zero edges and modifying no vertex of width $> w$. Also determine whether this monotone width invariant extends to budget $K \ge 2$ (prove or exhibit a minimal constructive counterexample).
2. **Schedule & elimination audit:** If the invariant holds, construct a strictly descending width-ordered budget-one closure (`WOC-1`) that replaces dynamic cut discovery, rank queries, pending match queues, duplicate offers, and $O(n)$ start-to-id directories with a single monotone pass over strip widths. Measure exact operation counts, working memory, and wall-clock time against the static-slice LIFO reference (`Frozen-1`, `bdf6d1ed`) and the dynamic-tree reference (`ConnectionCores`, `de3b61ac`).
3. **Evaluator handoff & joint opportunity:** Expose the exact object `WOC-1` (and any width-truncated prefix `WOC-1(>= w_min)`) hands to an evaluator without expanding it first:
   - What is the width-stratified anatomy of the 1-core $K_1$ (shared multi-occurrence phrases $w \ge 2$ vs single-occurrence chains $w = 1$)?
   - How does `WOC-1` perform when paired with (a) static-slice $K = 2..5$ completion + SLP emission, and (b) direct residual evaluation of $K_1$ / $K_1(\ge w_{\min})$, compared against matched end-to-end `Open` on the pinned Wikidata corpus?
   - Explicitly name every operation, pass, and intermediate representation **eliminated** versus **moved, deferred, or shared**.

## 2. Material Drawn On and Closest Prior Attempts

- **Drawn on (exact pins on `origin/master` `bc8fb453e4a7` plus linked receipts):**
  - `research/foundations/connection-cores/README.md` (`de3b61ac`): equal-width connection game, canonical $K$-core uniqueness theorem, $O(2^K K^2 r \log(2Kr))$ projected-search bound, 16.86M products and $>10^9$ AVL visits on 233 large Wikidata blocks.
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-0505-independent-static-intervals.md` (`46060d87`) and `research/synthesis/frozen/{FROZEN.md,core.hpp,core.csv}` (`bdf6d1ed`): static original-order intervals removing dynamic edge trees, leaving 110.43M rank queries (69.18M in Stage 1), 29.93M match proposals (20.12M in Stage 1, 9.54M duplicates), 20.53M Stage-1 boundary comparisons, and 7.2 MB/block of $O(n)$ directories.
  - `docs/journal/2026-12-12-swarm-choices-after-persistent.md` (`200186fd`): research framing on eliminating acquisition work and exposing what a construction hands to an evaluator.
- **Closest prior attempts (prior-attempt rule):**
  - `research/synthesis/free-closure-sweeps/` and `research/synthesis/free-closure-carry-depth/` (8 Dec): studied the *right-handed free closure* (17:01Z move system). There, a slid corner can cross wider bands, so one right-to-left sweep captures 94.9% of moves and full closure takes 4–9 sweeps with serial carry tails of length 8–221. **What changed:** in the symmetric equal-width connection-cores game at budget 1, a cut has $q = 1 \implies q - 1 = 0$ edge splits and every full match preserves width, yielding an exact single-pass descending-width invariant with zero extra sweeps or carry chains.
  - `research/synthesis/open-residual-run-floor/` and `frontier/dead-ends.tsv:139` (`residual-elimination-margin-price`, 8 Dec): showed that eliminating Open's width-1 thin-run residual (`LIMIT 1 -> 0`) cost $8.26\times$ the walk saved. **Why it matters here:** width-ordered closure naturally separates $w \ge 2$ shared phrases from $w = 1$ unique chains, letting us test directly whether `WOC-1`'s width-1 tail reproduces that same margin-price cliff or avoids it via $O(r)$ chain contraction.

## 3. Form of Result Sought

- **(d) Reformulation** with **(b) Computational bridge**: turn budget-1 dynamic discovery into a proved monotone width-order invariant with an exact $K = 2$ non-monotonicity witness, verify exactness exhaustively and on all 431 pinned Wikidata blocks, and quantify the resulting acquisition reduction and evaluator handoff against both `Frozen` and matched end-to-end `Open`.

## 4. Paper Estimate Against `Frozen` and `Open` (Pre-Data)

On the 233 large Wikidata blocks ($n_{\text{tot}} = 209{,}697{,}662$ inverse bytes, $15{,}141{,}602$ L runs, $r_{\text{tot}} = 15{,}143{,}105$ initial refined strips):
- `Frozen-1` (`bdf6d1ed`) incurs:
  - `69,176,376` rank calls,
  - `20,123,928` full-match proposals (`9,540,418` stale duplicates),
  - `20,528,760` two-pointer boundary scan steps,
  - `10,583,510` binary products, `12,769,550` budget-1 cuts,
  - `7.2 MB` per full 900 KB block in $O(n)$ dense `Directory` arrays + hierarchical bitmaps.
- `WOC-1` (paper prediction):
  - **Rank calls in Stage 1:** `69,176,376 -> 0` (100% eliminated; vertices carry strip-index slices `[l_lo, l_hi)` and `[f_lo, f_hi)` instead of rank coordinates).
  - **Match queue & duplicate offers in Stage 1:** `20,123,928` proposals / `9,540,418` duplicates `-> 0` (100% eliminated; active width-$w$ edges are read directly from `f_owner[s]` and `l_owner[s]` on strips of width $w$).
  - **Stage-1 $O(n)$ dense arrays:** `7.2 MB/block -> 0` (replaced by $O(r)$ per-strip arrays, $\approx 65\text{k}$ strips/block $\implies \sim 0.5\text{–}1.5\text{ MB}$ working set, $\sim 5\text{–}14\times$ smaller than $O(n)$).
  - **Boundary comparisons:** strictly $\le 20{,}528{,}760$ because maximal chains $v_0 \to \dots \to v_m$ are contracted once before scanning, and chains with $\deg_L(v_0)=1$ or $\deg_F(v_m)=1$ or $w=1$ skip scanning completely.
  - **Against Open:** Open's full block decode (construction + 4-lane walk + RLE1/CRC) runs at ~1.12 ms/block construction on i9 (about 27M walked edges across the 233 large blocks). `WOC-1` alone removes 50.4% of inverse slots (`209.7M -> 104.1M`) and 70.0% of edges (`15.14M -> 4.56M`) via `10.58M` products, leaving the remaining `104.1M` slots and `4.56M` edges to either $K=2..5$ completion (`+6.02M` products) or direct 1-core evaluation. The key empirical question is whether $O(r)$ width-ordered construction is cheap enough to compete with Open's construction budget, and how much of its cost sits in $w \ge 2$ versus $w = 1$.

## 5. Verification Checks and Stopping Criteria

1. **Exhaustive & adversarial small-case suite:**
   - All primitive binary BWTs ($n = 1..11$) and primitive ternary BWTs ($n = 1..8$) with every mark $p \in [0, n)$.
   - 5,000 randomized multi-alphabet BWTs ($|\Sigma| \in [2, 19]$, run-structured and uniform).
   - Non-primitive (multi-cycle) columns confirming exact cycle-obstruction detection without panic or infinite loop.
   - Check on every case: exact equality of `WOC-1` 1-core vertex set $\{(l, f, w)\}$, product count, cut count, and spelled words against both an independent `Frozen-1` LIFO implementation and a dense gap-path oracle (`Dense-1`).
2. **Minimal $K = 2$ non-monotonicity witness:** construct and verify a concrete minimal BWT where a budget-2 cut splits an edge and exposes a new cut inside a strictly wider vertex.
3. **Pinned Wikidata corpus (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`):**
   - Exact byte-for-byte + CRC32 match against `mibz2` on all 431 blocks (209,700,196 decoded bytes).
   - Exact integer match on the 233 large blocks against `bdf6d1ed:core.csv` (`vertices = 2,206,573`, `edges = 4,559,595`, `mass = 104,085,023`, `opened = 12,769,550`, `smooth = 10,583,510`).
   - Exact Stage-1 operation-count table, width-stratified census ($w \ge 16, 8, 4, 2$ vs $w = 1$), evaluator handoff audit, and paired single-thread VM wall timings against `Frozen` (`K=1` and `K=1..5`) and matched end-to-end `mibz2` `Open` (same blocks, same host, alternating rounds).
4. **Finite effort budget:** one bounded session inside the 2-hour lease; standalone Rust crate in `research/synthesis/width-ordered-budget-one-closure/` with no root `Cargo.toml` or `src/` edits, no hardware dispatch.

---

## 6. Mathematical Results

### Theorem 1 (Width-Ordered Budget-1 Closure — **PROVED**)

In the equal-width five-gap connection game (`de3b61ac`, `46060d87`), every vertex $v = ([l_{\text{lo}}, l_{\text{hi}}), [f_{\text{lo}}, f_{\text{hi}}), w, W)$ carries contiguous slices of the original refined strips in L-order and F-order, with total width $w = l_{\text{pos}}[l_{\text{hi}}] - l_{\text{pos}}[l_{\text{lo}}] = f_{\text{pos}}[f_{\text{hi}}] - f_{\text{pos}}[f_{\text{lo}}]$.

1. **Zero edge splits at budget 1:** Cutting a $q$-gap connection splits $q - 1$ edges (`de3b61ac`). At budget $q = 1$, $q - 1 = 0$: **no original refined strip is ever split**. Every budget-1 cut is a coincidence of an existing internal L-strip boundary and an existing internal F-strip boundary at the same local offset $0 < t < w$ inside a single vertex $v$.
2. **Strict width descent on cuts:** Cutting a vertex $v$ of width $w$ simultaneously at all its internal coincidences $0 < t_1 < \dots < t_k < w$ yields $k + 1$ sub-vertices of widths $t_1, t_2 - t_1, \dots, w - t_k$, **every one strictly smaller than $w$**, and **every one already coincidence-free** (any internal coincidence of a piece would have been a coincidence of $v$). No other vertex is modified.
3. **Width preservation on full matches:** Smoothing a non-protected full match $u \to v$ across a single original strip $s$ requires $\deg_F(u) = \deg_L(v) = 1$ with $w(u) = w(v) = w(s) = w$. It produces $C = (u.\text{L-slice}, v.\text{F-slice}, w, W_u W_v)$ of the **exact same width $w$**, modifying no other vertex and creating no new strip boundary.
4. **Degree-(2+, 2+) bypass:** Any coincidence-free vertex with $\deg_L \ge 2$ and $\deg_F \ge 2$ can never serve as either endpoint of a full match at any budget-1 width; it belongs immediately and permanently to the 1-core $K_1$.
5. **Single-pass descending schedule:** After splitting every initial F-bucket once at its coincidences (Step 0), process strip widths in **strictly decreasing order** $w = W_{\max}, \dots, 1$:
   - By strong downward induction on $w$, when the sweep reaches width $w$, no vertex of width $> w$ can ever split or match later, and no vertex of width $\ge w$ can ever be created by later widths $< w$.
   - The active width-$w$ full matches form a static vertex-disjoint union of directed paths (and, only on non-primitive multi-cycle inputs, directed cycles) over the strips of width $w$ where both `f_owner[s]` and `l_owner[s]` are populated ($s \neq p_{\text{strip}}$).
   - Contracting each maximal path $v_0 \to v_1 \to \dots \to v_m$ ($m \ge 1$) into $C$ yields a vertex of width $w$ that cannot match any other width-$w$ vertex (by maximality) nor any vertex of width $\neq w$.
   - Only if $w > 1$ and $\deg_L(v_0) \ge 2$ and $\deg_F(v_m) \ge 2$ can $C$ contain any coincidence; one two-pointer merge on $C$'s L/F strip slices either sends $C$ directly to $K_1$ (0 cuts) or splits $C$ into coincidence-free sub-vertices strictly at widths $< w$.
   - At $w = 1$, no internal offsets exist ($0 < t < 1$ is empty): zero scans and zero cuts occur; every maximal width-1 chain goes straight to $K_1$.
   - Upon finishing $w = 1$, every live vertex is coincidence-free and no non-protected full match exists anywhere; by the canonical-core uniqueness theorem (`de3b61ac`), the output equals the unique 1-core $K_1$. $\square$

6. **Prefix-closed truncation corollary:** Stopping the descending sweep at any threshold $w_{\min} \ge 1$ and emitting remaining live vertices yields an exact, coincidence-free partial 1-core $K_1(\ge w_{\min})$ preserving $\sum_{v \in K_1(\ge w_{\min})} w(v)\cdot |W(v)| = n$ and exact slot spelling, cleanly separating shared multi-occurrence phrases ($w \ge 2$) from single-occurrence width-1 chains ($w = 1$).

### Theorem 2 (Sharp Failure at Budget $K = 2$ — **PROVED BY MINIMAL CONSTRUCTIVE WITNESS**)

Width-ordered monotonicity **strictly fails at budget $K = 2$** because cutting a $q = 2$ path splits $q - 1 = 1$ edge and can cut a strictly wider vertex.

- **Smallest primitive binary counterexample ($n = 7$, verified exhaustively over all $n \le 7$ in `src/dense_oracle.rs` and `tests/invariants.rs`):**
  - $L = [1, 1, 1, 0, 0, 0, 0]$, $p = 4$ (primitive 7-cycle $\Psi(x) = (x+3) \bmod 7$).
  - Exact 1-core $K_1$: two vertices $v_0 = (0, 0, w = 4)$ and $v_1 = (4, 4, w = 3)$.
  - The unique $q = 2$ path starts at the internal L-cut of the **narrower** vertex $v_1$ ($w = 3$, offset $t = 1$, rank $L = 5$), traverses strip $s_0$ ($w = 3$) into the **strictly wider** vertex $v_0$ ($w = 4$, offset $t = 1$, rank $L = 1$, where $F = 1$ is an F-cut), splits 1 edge ($s_0$ into widths $1, 2$), and cuts the strictly wider $w = 4$ vertex into widths $(1, 3)$, immediately releasing a new budget-1 full match $(4, 4, 1) \to (0, 0, 1)$.
- **Consequence:** The zero-edge-split property ($q - 1 = 0$) of budget 1 is sharply necessary as well as sufficient for single-pass descending-width closure. Higher stages $K \ge 2$ cannot eliminate discovery by width ordering alone.

---

## 7. Verification Receipts

All checks implemented in safe Rust (`#![forbid(unsafe_code)]`) under `research/synthesis/width-ordered-budget-one-closure/`:

1. **Exhaustive & randomized small-case audit (`verify-small`, `results/verify_small.log`, `cargo test --release`):**
   - **4,012** exhaustive primitive binary columns ($n = 1..11$, all marks $p$),
   - **7,218** exhaustive non-primitive binary columns ($n = 2..9$, all marks $p$; exact cycle-obstruction parity with `Frozen-1`),
   - **9,705** exhaustive primitive ternary columns ($n = 1..8$, all marks $p$),
   - **5,000** randomized multi-alphabet BWTs (`3,410` primitive, `1,590` non-primitive; $|\Sigma| \in [2, 19]$).
   - **Total: 25,935 cases, 0 mismatches** across `WOC-1` vs `Frozen-1` (exact sorted vertex set, cuts, products, cycle flag), independent slot-by-slot `DenseBwt` oracle, direct `CoreEvaluator` (SLP + flat), `WOC-1 -> Frozen K>=2` full completion, and truncated `WOC-1(w_min in {2, 4})`.
2. **Pinned Wikidata corpus (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `results/wikidata_summary.log`, `results/wikidata_blocks.csv`):**
   - **431 / 431 blocks** (209,700,196 decoded bytes): **byte-exact and CRC32-exact** against shipped `mibz2::bwt::OpenCells` across `Frozen-1..5`, `WOC-1 + Frozen-2..5`, and `WOC-1 + CoreEvaluator(flat)`.
   - Exact integer match on all 233 large blocks ($n \ge 500{,}000$; $n_{\text{tot}} = 209{,}697{,}662$, $15{,}141{,}602$ L runs) with `bdf6d1ed:core.csv`: final budgets `k=3: 79, k=4: 146, k=5: 8` with identical $K = 5$ block IDs `[5, 17, 106, 145, 221, 237, 371, 409]`.

---

## 8. Operation Counts, Elimination Audit, and Width-Stratified Anatomy

### 8.1 Stage-1 Comparison on 233 Large Wikidata Blocks (`Frozen-1` vs `WOC-1`)

| Metric (233 large blocks) | `Frozen-1` (`bdf6d1ed` port) | `WOC-1` (this work) | Delta | Classification |
|---|---:|---:|---:|---|
| Initial refined strips $r$ | 15,143,105 | 15,143,105 | 0 | Conserved input |
| 1-core vertices $|V_1|$ | 2,206,573 | 2,206,573 | 0 | Exact canonical identity |
| 1-core edges $|E_1|$ | 4,559,595 | 4,559,595 | 0 | Exact canonical identity |
| 1-core live slots (mass) | 104,085,023 | 104,085,023 | 0 | Exact canonical identity |
| Budget-1 cuts opened | 12,769,550 | 12,769,550 | 0 | Exact canonical identity |
| Budget-1 binary products | 10,583,510 | 10,583,510 | 0 | Exact canonical identity |
| **Stage-1 rank queries** | **69,176,376** | **0** | **-100.0%** | **ELIMINATED** |
| **Stage-1 match proposals (`pending`)** | **20,123,928** | **0** | **-100.0%** | **ELIMINATED** |
| **Stage-1 stale duplicate offers** | **9,540,418** | **0** | **-100.0%** | **ELIMINATED** |
| **Stage-1 $O(n)$ `Axis` bitmaps + `Directory(n)`** | **7.2+ MiB/block** (12.73 MiB peak) | **0** ($O(r)$ peak 9.34 MiB worst block) | **-100% $O(n)$** | **ELIMINATED in Stage 1** (deferred if $K \ge 2$ runs) |
| Two-pointer boundary scan steps | 20,528,760 | 20,528,760 | 0.00% | **CONSERVED** (18.29M Step 0 + 2.24M chain) |
| Strip width bucketing (Step 1) | 0 | $O(r)$ counting sort (87.8 ms) | +87.8 ms | **MOVED** (replaces rank+queue discovery) |

**Downstream $K = 1..5$ effect (`WOC-1 + Frozen-2..5` vs `Frozen-1..5`):**
- Total rank calls: `110,426,856 -> 39,593,705` (**-64.14%**).
- Total match proposals: `29,932,507 -> 9,788,166` (**-67.30%**); duplicates: `13,332,087 -> 3,782,061` (**-71.63%**).
- $K \ge 2$ bitmap finds / probes also drop (`27,168,344 / 60,579,330 -> 24,383,112 / 52,660,752`, **-10.3% / -13.1%**) and total products drop by `10,805` (`16,600,420 -> 16,589,615`) because `WOC-1` hands uncut heads to Stage 2 in width-ordered vertex order instead of LIFO arrival order.
- Note on conserved boundary scans: **89.1%** (`18,287,480 / 20,528,760`) of all Stage-1 comparisons happen in **Step 0 (initial F-buckets)**, yielding **92.3%** (`11,787,523 / 12,769,550`) of all budget-1 cuts before a single smoothing occurs. In chain contraction (`1,797,828` chains, max length `197`), `1,072,534` chains (**59.7%**) skip scanning altogether ($w = 1$ or $\deg = 1$), while `238,139` vertices go straight to $K_1$ on birth ($\deg_L, \deg_F \ge 2$).

### 8.2 Width-Stratified Anatomy of `WOC-1` (233 Large Blocks)

| Width band | Init strips | Chains ($m \ge 1$) | Products | Chain scans | Chain cuts | 1-core vertices | 1-core mass (slots) |
|---|---:|---:|---:|---:|---:|---:|---:|
| **`w = 1`** | **10,852,838** (71.7%) | 771,058 | **8,168,377** (77.2%) | **0** | **0** | 985,469 | 985,469 (0.95%) |
| `w = 2..3` | 2,093,415 | 627,915 | 1,226,485 | 544,062 | 530,737 | 543,650 | 1,263,822 (1.21%) |
| `w = 4..7` | 797,620 | 142,696 | 446,122 | 154,141 | 121,204 | 230,716 | 1,150,568 (1.11%) |
| `w = 8..15` | 605,237 | 94,288 | 353,895 | 103,077 | 69,856 | 154,502 | 1,677,475 (1.61%) |
| `w = 16..63` | 524,745 | 102,287 | 259,456 | 170,609 | 85,539 | 176,481 | 5,384,398 (5.17%) |
| **`w >= 64`** | 269,250 | 59,584 | 129,175 | 1,269,391 | 174,691 | **115,755** (5.2%) | **93,623,291** (**89.95%**) |
| **Total** | **15,143,105** | **1,797,828** | **10,583,510** | **2,241,280** | **982,027** | **2,206,573** | **104,085,023** |

**Two structural revelations from this table:**
1. **The $w = 1$ margin-price cliff:** `8,168,377` of the `10,583,510` Stage-1 products (**77.2%**) occur at $w = 1$ — zero cuts, zero scans, 100% single-occurrence chains removing only `8.17M` walk steps (`3.9%` of $n$, `1.00` slot/product). By contrast, $w \ge 2$ uses only `2,415,133` products (**22.8%**) to perform **100%** of all `12.77M` budget-1 cuts and eliminate **`97.44M` slots (`46.5%` of $n$, `40.35` slots/product)**. This is the exact five-gap counterpart of Open's `LIMIT 1 -> 0` thin-run cliff (`frontier/dead-ends.tsv:139`).
2. **Where the surviving 1-core mass lives:** **`93,623,291` of the `104,085,023` remaining 1-core slots (`89.95%`)** sit inside just **`115,755` wide vertices ($w \ge 64$, mean width 809)**.

---

## 9. What `WOC-1` Hands an Evaluator Without Expanding It

Without running $K \ge 2$ or expanding any grammar word first, `WOC-1(w >= w_min)` hands an evaluator a compact, cache-resident **$O(|V_1| + |E_1|)$ labelled interval-exchange graph** (`CoreEvaluator`, `src/evaluator.rs`) with **zero $O(n)$ or $O(\text{mass})$ tables**:
- Every live vertex stores its F-edge slice `[f_lo, f_hi)` (mean out-degree **2.07** at $w_{\min} = 1$) and grammar word ID `v_word`.
- Every live F-edge stores `(end_off, target_v, target_base_off)` because budget 1 splits zero original strips.
- Peak per-block graph size at $w_{\min} = 1$ is **`846.4 KiB`** (+ **`244.0 KiB`** flat word pool if words are spelled once before walking).

### Truncation Sweep `WOC-1(w >= w_min)` + Direct `CoreEvaluator` (233 Large Blocks)

| $w_{\min}$ | Products | Cuts | $|V|$ | $|E|$ | Walk steps | Bytes / step | Max graph KiB |
|---:|---:|---:|---:|---:|---:|---:|---:|
| **1 (full 1-core)** | 10,583,510 | 12,769,550 | 2,206,573 | 4,559,595 | 104,085,023 | 2.015 | 846.4 |
| **2 (shared only)** | 2,415,133 | 12,769,550 | 10,374,950 | 12,727,972 | 112,253,400 | 1.868 | 4,441.1 |
| 4 | 1,188,648 | 12,238,813 | 11,070,698 | 13,954,457 | 114,969,603 | 1.824 | 4,559.7 |
| 8 | 742,526 | 12,117,609 | 11,395,616 | 14,400,579 | 117,160,736 | 1.790 | 4,559.0 |
| 16 | 388,631 | 12,047,753 | 11,679,655 | 14,754,474 | 120,894,262 | 1.735 | 4,558.2 |

At $w_{\min} = 1$, direct 1-core evaluation cuts walk steps by **50.36%** vs raw LF (`209.70M -> 104.09M`, `2.015 B/step`), with `23.2%` degree-1 jumps (0 search), `58.8%` tiny linear scans, and `18.0%` binary searches (mean `2.454` strip probes/step). However, because `89.95%` of live slots remain inside `115,755` unsplit $w \ge 64$ vertices, `104.09M` walk steps is still $\sim 3.8\times$ Open's walked edges ($\sim 27\text{M}$ across the 233 blocks).

---

## 10. Paired VM Wall Timings and Sub-Phase Dissection

Host: 2-vCPU Intel Xeon @ 2.30 GHz (AVX2), Rust 1.99.1 (`--release`, LTO thin), single-threaded, 233 large Wikidata blocks (`209,697,662` inverse bytes), 5 paired alternating rounds starting from entropy-decoded `Symbols` (fully paid: MTF, construction, evaluation/emission, `unrle`, `crc32`).

### 10.1 Full-Decode & Stage-1 Paired Comparison (`results/wikidata_summary.log`, scalar MTF, fresh allocs)

| Arm (233 large blocks, from `Symbols`) | Median (ms) | Min (ms) | vs Open | vs Frozen |
|---|---:|---:|---:|---:|
| 1. **Matched `Open`** (`mibz2::bwt::OpenCells` full decode) | **545.6** | **517.6** | **1.00×** | — |
| 2. `Frozen-1` Stage 1 only | 3,693.3 | 3,568.1 | 6.77× | 1.000× F1 |
| 3. `WOC-1` Stage 1 only | 2,079.6 | 2,055.1 | 3.81× | **0.563× F1 (1.78× faster)** |
| 4. `WOC-1(w>=2)` Stage 1 only | 1,537.6 | 1,478.3 | 2.82× | **0.416× F1 (2.40× faster)** |
| 5. `Frozen-1..5` + SLP emit + RLE1 + CRC | 7,751.4 | 7,415.9 | 14.21× | 1.000× F15 |
| 6. `WOC-1 + Frozen-2..5` + SLP emit + RLE1 + CRC | 8,623.6* | 6,413.4 | 15.81×* (12.4× min) | 0.865× F15 (min) |
| 7. `WOC-1 + CoreEval(flat)` + RLE1 + CRC | 5,582.9 | 4,835.0 | 10.23× | 0.720× F15 |
| 8. `WOC-1(w>=2) + CoreEval(flat)` + RLE1 + CRC | 4,916.3 | 4,884.1 | 9.01× | 0.634× F15 |

*\*Rounds 3–5 experienced shared-host VM preemption spikes on multi-second arms (visible in raw round logs); `min_ms` reflects unpreempted rounds 1–2.*

### 10.2 Reused-Scratch Streaming Benchmark with Shipped SIMD `runs::front` (`results/dissect_stream.log`)

To remove scalar-MTF and per-block `malloc`/page-fault overhead and match `Open`'s own `Scratch` discipline, we paired `WocScratch` directly with `mibz2::runs::front` (feature `moonshot`, read-only access to `Runs::records()`) and skipped indexing strips with $w < w_{\min}$:

| Arm (5 paired rounds, reused scratch, SIMD MTF) | Median (ms) | Min (ms) | vs Open |
|---|---:|---:|---:|
| **Matched `Open`** (`mibz2::bwt::OpenCells` full decode) | **556.9** | **549.0** | **1.00×** |
| SIMD `runs::front` + coalesce only | 142.8 | 142.4 | 0.26× |
| SIMD `runs::front` + **`WOC-1(w >= 1)`** (all 10.58M products) | **1,771.5** | **1,680.9** | **3.18×** |
| SIMD `runs::front` + **`WOC-1(w >= 2)`** (2.42M shared products) | **1,062.8** | **1,056.7** | **1.91×** |
| SIMD `runs::front` + **`WOC-1(w >= 16)`** (0.39M wide products) | **737.1** | **711.2** | **1.32×** |

### 10.3 Exact Internal Sub-Phase Dissection (Reused Scratch, SIMD MTF)

| Sub-phase | `WOC-1(w >= 1)` | `WOC-1(w >= 2)` | `WOC-1(w >= 16)` | Notes |
|---|---:|---:|---:|---|
| MTF (`runs::front` + coalesce) | 140.8 ms (8.2%) | 144.0 ms (13.0%) | 137.0 ms (18.8%) | Shared with Open |
| Refine $O(r)$ strips (`l_pos/f_pos/l_to_f/f_to_l`) | 225.4 ms (13.2%) | 230.9 ms (20.9%) | 207.5 ms (28.5%) | 15.14M refined strips |
| Step 0 F-bucket coincidence scan | 246.4 ms (14.4%) | 277.8 ms (25.1%) | 259.0 ms (35.5%) | 18.29M scans -> 11.79M cuts |
| Step 1 strip width bucketing | 87.8 ms (5.1%) | 144.5 ms (13.1%) | 64.9 ms (8.9%) | $O(r)$ counting sort |
| Step 2 $w \ge 2$ chain closure | 322.0 ms (18.8%) | 309.5 ms (28.0%) | 60.4 ms (8.3%) | 2.42M shared products, 0.98M cuts |
| **Step 2 $w = 1$ chain closure** | **689.3 ms (40.3%)** | **0.0 ms** | **0.0 ms** | **8.17M unshared products, 0 cuts** |
| **Total Stage 1** | **1,711.7 ms (3.07× Open)** | **1,106.7 ms (1.99× Open)** | **728.8 ms (1.31× Open)** | |

Plus downstream full-decode phases (from single-pass dissection):
- `WOC -> F25` $O(n)$ `Directory` initialization: **382.3 ms** (`0.69× Open`)
- `Frozen K = 2..5` head-retry sweeps: **2,126.0 ms** (`3.82× Open`)
- **Binary-SLP stack expansion (`Book::spell`, 209.7 MB):** **1,971.9 ms (`3.54× Open`)**
- `CoreEvaluator::build` + `evaluate_flat_words`: **157.7 ms + 2,513.4 ms** (`4.80× Open`)
- `unrle` + `crc32` (209.7 MB): **52.4 ms** (`0.09× Open`)

---

## 11. Synthesis: Joint Opportunity and Why No i9 Dispatch Is Warranted

1. **Verdict — POSITIVE MATHEMATICAL INVARIANT & STAGE-1 ELIMINATION; SCOPED OBSTRUCTION AGAINST OPEN AS A STANDALONE DECODER:**
   - **Proved & verified:** Width-ordered closure replaces all Stage-1 dynamic discovery with a monotone invariant (`69.18M -> 0` rank calls, `20.12M -> 0` proposals, `9.54M -> 0` duplicates, zero $O(n)$ Stage-1 arrays, `1.78×–2.40×` faster than `Frozen-1`), and the minimal $n = 7$ witness proves this invariant is sharp at $K = 1$ ($q - 1 = 0$).
   - **Why complete decoding remains far behind Open (`3.18×` Stage 1 alone; `9.0×–12.4×` full decode):** Four concrete, non-VM structural bills remain exposed by our dissection:
     1. **`w = 1` chain closure (`689 ms = 1.24× Open`):** 77.2% of Stage-1 products chase unshared width-1 pointers for 1 byte each. Any viable five-gap-derived architecture **must stop width-ordered closure at $w \ge 2$ (or higher)** rather than constructing width-1 SLP rules.
     2. **Strip refinement + Step-0 F-bucket scan (`472 ms = 0.85× Open`):** even *before* any closure, materialising `RefinedColumn` and intersecting `18.29M` initial F-bucket boundaries consumes nearly Open's entire decode budget unless fused directly into MTF/run formation.
     3. **`K = 2..5` discovery on the `115,755` surviving wide vertices (`2,126 ms = 3.82× Open`):** width ordering cannot handle $K \ge 2$ (Theorem 2); eliminating $K \ge 2$'s `24.38M` bitmap finds and `39.59M` rank calls requires local witness tracking on static slices (`46060d87`, Opportunity 3).
     4. **Binary-SLP emission (`1,972 ms = 3.54× Open`):** even with zero-cost construction, per-byte binary-SLP expansion loses to Open by $3.5\times$. A bulk/shared-spelling or span writer is a prerequisite for any grammar-producing constructor.
2. **Hardware decision:** **No i9 research dispatch is requested.** Every remaining gap is a multi-factor algorithmic/operation-count gap (`104M` walk steps, `8.17M` width-1 chases, `2.1s` $K \ge 2$, `2.0s` binary-SLP expansion), not a VM-vs-i9 microarchitectural flip.
3. **What changed in the programme's picture:**
   - Establishes the exact algebraic boundary ($q - 1 = 0 \iff K = 1$) where dynamic cut discovery collapses to a single width-ordered pass.
   - Connects the five-gap connection game directly to the programme's thin-run wall (`residual-elimination-margin-price`): `WOC-1` exposes that `77.2%` of Stage-1 products are unshared $w = 1$ chains while `89.95%` of surviving 1-core mass sits in `115,755` wide ($w \ge 64$) vertices.
   - Hands downstream investigations (`K >= 2` local cut witnesses and shared-spelling/span writers) a verified, zero-rank, $O(r)$ Stage-1 front-end (`WOC-1` / `WOC-1(w >= 2)`) and exact per-phase break-even targets (`<= 0.55s` total for all 233 large blocks on this host).

## 12. Reproduction

```sh
# 1. Unit tests (exhaustive binary n<=9, minimal n=7 K=2 witness, WocScratch parity)
cargo test --release --manifest-path research/synthesis/width-ordered-budget-one-closure/Cargo.toml

# 2. Full 25,935-case small & randomized verification + K=2 counterexample
research/synthesis/width-ordered-budget-one-closure/target/release/width-ordered-budget-one-closure verify-small

# 3. Build pinned wikidata.bz2 from origin/bench-data windows and run full 431-block audit + paired benchmarks
#    (verify sha256 == 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915)
research/synthesis/width-ordered-budget-one-closure/target/release/width-ordered-budget-one-closure wikidata /path/to/wikidata.bz2 --csv results/wikidata_blocks.csv --bench-rounds 5
research/synthesis/width-ordered-budget-one-closure/target/release/width-ordered-budget-one-closure dissect-stream /path/to/wikidata.bz2 5
```

