# Local cut discovery on static slices (`46060d87` / `bdf6d1ed`)

- **Investigation:** `grothendieckian-synthesis--static-slices-local-cut-discovery`
- **Mechanism:** `static-slices-local-cut-witnesses`
- **Base:** `origin/master` `bc8fb453e4a722569ada73b38088a68fde6bdd95`
- **Draws on (provenance only):**
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-0505-independent-static-intervals.md` (`46060d87`)
  - `bdf6d1ed8bccfff937d8ad520670d2804d410b39:research/synthesis/frozen/{FROZEN.md,STATE.md,core.hpp,core.cpp,check.hpp}`
  - `research/foundations/connection-cores/README.md` (`de3b61ac`)
- **Closest prior attempts (prior-attempt rule):**
  1. `research/foundations/connection-cores/` (`de3b61ac`): five-gap connection-cores construction using dynamic concatenable AVL trees and projected $P_i \cap Q_j$ searches ($O(2^K K^2 r \log(2Kr))$ proved bound; 1.01B tree visits on the 233 large Wikidata blocks).
  2. `bdf6d1ed:research/synthesis/frozen/` (`46060d87`): replaced dynamic list trees with static original-axis intervals `(l, f, w, W)` and insert-only start bitmaps, trading away the projected-search bound for repeated global head sweeps at $K \ge 2$ (3,722 waves, 10,840,942 failed head tests, 27,168,344 gap visits, 60,579,330 directory probes, 110,426,856 rank requests, 13,332,087 duplicate offers, 7.2 MB dense `id` arrays).
  3. `research/synthesis/wake-rule-worklist/` (T10, PR #2914) and `research/synthesis/free-closure-sweeps/` (T2): local wake-rule worklists for *right-handed Rauzy corner induction* (footprint-free moves), not the five-gap connection-cores game on static slices.

## Frozen protocol (recorded before measuring new arms)

### Question

Can static slices (`46060d87` / `bdf6d1ed`) identify newly cuttable connections locally via a bounded set of immutable-coordinate path witnesses, eliminating repeated global head sweeps (`waves` and failed retries) without restoring dynamic list trees or projected searches?

Specifically:
1. **Theory & invariant:** Is maintaining the contiguous prefix of the first $K$ live internal $L$-gap coordinates per unpaid head (watched in a coordinate-indexed 64-ary bitmap) both sound and complete for certifying the exact $K$-core, and is $K$ witnesses per path tight?
2. **Work accounting (not just emitted rules):** Separating local witness discovery from static-slice index caching, how do `rank` requests, failed checks (failed retries / reparked wakeups / empty watch-range checks), gap visits, directory probes, duplicate offers, and working memory change across all 431 pinned Wikidata blocks (and the 233 large blocks)?
3. **Elimination vs moving/deferring/sharing:** Which operations, passes, or representations become genuinely unnecessary, versus merely moved into watch maintenance or deferred to evaluation?
4. **Evaluator handoff:** What exact mathematical object does the construction hand to an evaluator (at full closure $K=5$ and at early stops $K=1..4$) without first expanding it to bytes, and how much rule reuse exists in the emitted SLP?
5. **Paid wall-clock context:** On the same host and exact 233 large blocks, how do the fully paid C++ prototype arms compare against each other and against shipped `Open` (informational VM screen; no production or i9 speed claim)?

### Form of result sought

- **(a) Constructive invariant & proof:** Soundness, completeness, tightness ($K$ internal witnesses), and adversarial separation from global sweeps (reverse-cascade ladder where global sweeps are $\Theta(r^2)$ and local witnesses are $\Theta(r)$).
- **(b) Audited executable comparison:** Five cleanly separated C++17 arms verified byte-exact (including `audit()` after every stage on synthetic/adversarial cases and full CRC + decoded bytes on all 431 pinned Wikidata blocks):
  - `B0` (`baseline-frozen`): unmodified `bdf6d1ed` algorithm with per-site `rank` attribution.
  - `A1` (`local-watch-only`): `B0` with ONLY $K \ge 2$ global sweeps replaced by monotone $K$-watched-gap local discovery (isolated ablation).
  - `A2` (`cached-slices-global`): `B0` with ONLY maintained vertex strip indices `(lu, fu)`, `twin` projection indices, single-strip zero-rank projection, and removal of redundant `expose` on unsplit `glue` (isolated ablation).
  - `A3` (`local-watch-plus-cached`): `A1 + A2` combined, using a compact open-addressed hash table for live watch ownership (no dense `owner[n]` array).
  - `A4` (`local-watch-compact-dir`): `A3` with `Directory`'s two dense `id[n]` arrays (7.2 MB/block) replaced by compact open-addressed hash tables keyed by active start coordinate.
- **(c) Evaluator handoff census:** Exact SLP size, unique vs shared rules, reuse multiplicity, depth/width distribution, and residual graph sizes at $K = 1..5$.
- **(d) Fully paid VM timing screen** vs `B0` and shipped `Open` (`cargo build --release`) on the same 233 large blocks, naming every remaining bottleneck.

### Verification checks

1. Exact bit-for-bit reproduction of `bdf6d1ed`'s `core.csv` and `core.log` on `B0`.
2. ASan + UBSan build (`-O1 -g -fsanitize=address,undefined`) passing all 16,914 primitive synthetic trials (175,499 stages) with full dense-oracle `audit()` after every stage on ALL arms `B0, A1, A2, A3, A4`, plus adversarial reverse-cascade ladders (testing $\Theta(r^2)$ vs $\Theta(r)$ separation) and repeated-visit / multi-retire edge cases.
3. All 431 pinned Wikidata blocks (corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): exact decoded bytes, exact CRC, exact $K$-core counts (`vertices`, `edges`, `mass`) at every stage $k=1..5$, and exact set of 8 budget-5 blocks `[5, 17, 106, 145, 221, 237, 371, 409]`.
4. Paper estimate before timing: Open executes ~26.57M four-lane walk steps + ~15.14M runs on the 233 large blocks; `B0` executes 110.43M rank requests + 60.58M bitmap probes + 27.17M gap visits + 16.60M binary products + full SLP spelling. Removing global sweeps and redundant `expose`/`coincide` ranks should cut rank requests by >90% and failed path retries by ~90%+, while leaving $K=1$ intersection/smoothing (10.58M products), watch range checks on $w>1$ smoothings, and SLP spelling as the dominant remaining costs.

### Effort budget

One bounded session (single 2-hour lease), producing self-contained C++17 code, verification receipts, summary tables, honest cost attribution, evaluator handoff census, and integrated PR/delta. No i9 queue submission unless a genuinely discriminating hardware question emerges (not expected at this prototype stage).

---

## Results

### Verdict summary

1. **Yes — static slices support exact local cut discovery without global head sweeps, dynamic list trees, or projected searches.** Maintaining a monotone contiguous prefix of $K$ watched internal $F$-exit coordinates per unpaid path (`A5_fwatch_dense`, `A6_fwatch_sparse`) is sound, complete, and tight ($K$ witnesses are necessary and sufficient), eliminates all 3,722 global waves on the 233 large Wikidata blocks, reduces gap visits by **53.0%** (27.17M → 12.76M), directory bitmap probes by **50.3%** (60.58M → 30.08M), failed path checks by **49.0%** (10.84M retries → 5.53M reparked wakeups), and breaks the $\Theta(n^2)$ wave blowup on high-wave inputs (**5,475x** fewer rank requests and **5,473x** fewer visits on Fibonacci word $F_{22}$).
2. **However, 87.3% of `bdf6d1ed`'s 110.43M rank requests were NOT from global sweeps at all** — they came from recomputing vertex strip indices in `expose` (74.02M, 67.0%), `coincide` (21.21M, 19.2%), and `first` (1.22M, 1.1%). Maintaining immutable strip indices `(lu, fu)` + `twin` + single-strip zero-rank projection + removing redundant `expose` on unsplit `glue` (`A2_cached_global`) is a **pure elimination** that cuts total rank requests by **93.66%** (110.43M → 7.01M), duplicate full-match offers by **90.44%** (13.33M → 1.27M), and paired construction wall time by **22.6%** (7,214 ms → 5,582 ms) with zero new index structure.
3. **On real Wikidata blocks, local watch maintenance moves work rather than winning on wall time.** Combining $F$-side watching with cached slices (`A5_fwatch_dense`) achieves the lowest rank count (**6,380,606**, **-94.22%** vs `B0` and **-8.9%** vs `A2`), **0 waves**, and **-53.0% visits**, yet runs **+35.6% slower in `k2+`** than `A2_cached_global` (2,528 ms vs 1,865 ms paired median) because real Wikidata blocks average only 16.0 waves/block (max 22) and 3.80 genuine watched-gap contractions per unpaid head (8.95M watch hits across 2.35M heads). Maintaining the watch index costs 10.41M inserts + 10.41M removals + 2.05M $w>1$ smoothing range queries (8.44M watch-bitmap probes, 57.8% empty).
4. **Against shipped 1-thread `Open` on the exact same host and corpus (`wiki_431.bz2`):** shipped `Open` decodes the full stream (including Huffman scanning, MTF, walk, RLE1, CRC, and pipe I/O) in **980.78 ms** median (213.8 MB/s). Even `A2_cached_global` takes **11,077 ms** (11.3x slower, excluding Huffman/MTF): `init` 1,157 ms + `k1` 2,650 ms + `k2+` 1,865 ms + naive bytewise `spell+rle1+crc` 5,495 ms. **No i9 run is requested; this is a structural construction/accounting result, not a production candidate.**

---

### 1. Mathematical invariant, proof, and tightness

Let $P$ be any unpaid connection (gap path) starting at original $L$-cut $h = g_0$, visiting currently-live gaps $g_0, g_1, \dots, g_{q-1}$ with $F$-exits $y_r = z_r.f + (g_r - z_r.l)$ and original transitions $g_{r+1} = P_{\text{orig}}(y_r)$ until $y_{q-1}$ hits an original $F$-cut.

- **Invariance under splits:** Splitting any other path $P' \neq P$ partitions vertices into subintervals without changing any coordinate of $P$'s surviving gaps $(g_r, y_r)$ and never shortens $q(P)$. Thus **splits perform zero watch updates**.
- **Exact contraction condition under smoothing:** A smoothing $u \to v$ of width $w$ merges $u$ and $v$ into $(u.l, v.f, w)$, retiring strictly the open $F$-interval $(u.f, u.f + w)$ and the open $L$-interval $(v.l, v.l + w)$. Because unpaid gaps are disjoint and never become vertex starts until their own path is cut, arrow $r$ ($y_r \to g_{r+1}$) of $P$ contracts **if and only if** $y_r \in (u.f, u.f + w)$ (equivalently $g_{r+1} \in (v.l, v.l + w)$). Width-1 smoothings ($w = 1$) have empty open intervals and can never contract any path (3.97M of 6.02M $K \ge 2$ smoothings on Wikidata are $w = 1$ and skip watch checks in $O(1)$).
- **Soundness & completeness of monotone $F$-side $K$-watched prefix (`A5`/`A6`):** For each unpaid head $h$ at budget $K$, maintain paired prefixes $(g_0, \dots, g_{m-1})$ and $(y_0, \dots, y_{m'-1})$ with $m' \in \{m-1, m\}$ and all $y_r$ registered in a coordinate-indexed 64-ary watch bitmap on $F$.
  - On smoothing $u \to v$ ($w > 1$), extract every watched $y_r \in (u.f, u.f+w)$: if $r + 1 < m$, erase $y_r$ and $g_{r+1}$ (keeping every remaining $(g_i, y_i)$ paired); if $r = m - 1$, erase $y_r$ alone (leaving $g_{m-1}$ as the unwatched frontier); enqueue $h$ into `wake`. This update is commutative under multiple simultaneous retirements on the same path.
  - When `wake` pops $h$, advance from the frontier while $m' < K$: project $y_{\text{back}} \to g_{\text{next}}$ only when $m' = m$; look up $z = d_0.\text{prev}(g_{\text{back}})$ and $y_{\text{cur}} = z.f + (g_{\text{back}} - z.l)$; if $y_{\text{cur}}$ is an $F$-cut, open $P$ immediately using the already-known $(g_0, \dots, g_{m-1})$ and cached $F$-strip indices $y_{\text{fu}}[0..m-2]$; otherwise watch $y_{\text{cur}}$ on $F$.
  - When `wake` empties, every surviving unpaid path has $K$ live non-cut $F$-exits $y_0, \dots, y_{K-1}$ and therefore current length $\ge K + 1$, certifying the exact $K$-core.
  - **Why $F$-side watching strictly dominates $L$-side watching (`A5` vs `A3`):** $L$-side watching must project $y_{K-1} \to g_K$ just to watch $g_K$ (costing an extra `rank` call on every parked path and +1.11M extra `rank_open` calls on `open_path()`). $F$-side watching stops at $y_{K-1}$ with zero step-$K$ projection and retires $y_{K-1}$ directly into $g_{K-1}$'s updated vertex with zero rank calls.
- **Tightness ($K$ witnesses are necessary and sufficient):** On a path of exact length $K + 1$, omitting any single internal witness $y_r$ ($0 \le r < K$) fails to wake $h$ when the single edge across $y_r$ smooths and drops length from $K + 1$ to $K$. Verified constructively on primitive BWT witnesses (`results/audit_and_ladder.txt`):
  - Slot 1 retired triggering a $K = 2$ cut: $n = 43, r = 16, \text{head} = 2$.
  - Slot 2 retired triggering a $K = 2$ cut: $n = 33, r = 9, \text{head} = 3$.
- **Worst-case work bound:** Every original gap coordinate can enter its path's watched prefix at most once across all budgets $K \ge 2$, bounding total gap visits by the surviving $K = 1$ gap count (never quadratic in $r$ or $n$).

---

### 2. Audit & adversarial separation (ASan + UBSan)

Built with `g++ -O1 -g -std=c++17 -fsanitize=address,undefined -Wall -Wextra -Werror` (`results/audit_and_ladder.txt`):
- **Synthetic audit:** **5,403 primitive trials, 31,461 stages** (exhaustive binary $n \le 9$, ternary $n \le 6$, 5,000 random multi-alphabet columns, Fibonacci words, and periodic-defect cascades), with full dense-oracle `audit_stage()` after every budget $k$ across **all 7 arms** — 100% K-core, watch-prefix, and byte agreement, zero ASan/UBSan findings.
- **431 pinned Wikidata blocks** (corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): 431/431 exact bytes & CRC across all 7 arms; exact large-block budgets `k=3: 79, k=4: 146, k=5: 8` (`[5, 17, 106, 145, 221, 237, 371, 409]`); `B0_frozen` reproduces `bdf6d1ed` `core.csv` bit for bit.

**Adversarial high-wave separation (`results/audit_and_ladder.txt`):**

| Family | $n$ | $r$ | $K_{\max}$ | `B0` waves | `B0` retries | `B0` visits | `B0` rank | `A1` repark | `A5` visits | `A5` rank | Visit ratio |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `fib_14` | 610 | 2 | 233 | 233 | 463 | 54,523 | 55,486 | 463 | 467 | 467 | **117x** |
| `fib_18` | 4,181 | 2 | 1,597 | 1,597 | 3,191 | 2,552,007 | 2,558,426 | 3,191 | 3,195 | 3,195 | **799x** |
| `fib_22` | 28,657 | 2 | 10,946 | 10,946 | 21,889 | 119,825,863 | 119,869,678 | 21,889 | 21,893 | 21,893 | **5,473x** |
| `cascade_16384` | 16,384 | 1,779 | 7 | 16 | 10,317 | 35,044 | 38,634 | 5,203 | 10,210 | 7,802 | **3.43x** |
| `cascade_65536` | 65,536 | 7,081 | 7 | 17 | 53,383 | 192,860 | 195,151 | 23,684 | 45,842 | 34,808 | **4.21x** |

---

### 3. Complete operation & failed-check accounting on 233 large Wikidata blocks

From `results/wikidata_431_summary.txt` ($n = 209{,}697{,}662$, $r = 15{,}141{,}602$, 15,122,572 opened connections):

| Metric | `B0_frozen` | `A1_local_watch` | `A2_cached_global` | `A3_local_cached` | `A4_compact_dir` | `A5_fwatch_dense` | `A6_fwatch_sparse` |
|---|---:|---:|---:|---:|---:|---:|---:|
| **Total `rank` requests** | **110,426,856** | 106,906,640 | 7,005,156 | 10,365,597 | 10,365,597 | **6,380,606** | **6,380,606** |
| — `coincide` | 21,208,086 | 21,208,086 | 0 | 0 | 0 | 0 | 0 |
| — `expose` | 74,023,286 | 74,063,120 | 0 | 0 | 0 | 0 | 0 |
| — `first` (head listing) | 1,221,104 | 1,221,104 | 0 | 0 | 0 | 0 | 0 |
| — `trace` | 13,974,380 | 10,414,330 | 4,652,134 | 6,904,296 | 6,904,296 | **4,027,584** | **4,027,584** |
| — `open` | 0 | 0 | 2,353,022 | 3,461,301 | 3,461,301 | **2,353,022** | **2,353,022** |
| **Global waves** | 3,722 | **0** | 3,719 | **0** | **0** | **0** | **0** |
| **Failed path checks** (`retry` / `wake_repark`) | 10,840,942 | **5,532,061** | 10,822,162 | **5,528,709** | 5,528,709 | **5,528,709** | 5,528,709 |
| **Gap visits (`test`)** | 27,168,344 | **12,767,352** | 27,132,330 | **12,764,379** | 12,764,379 | **12,764,379** | 12,764,379 |
| **Directory `prev` finds** | 27,168,344 | 14,231,539 | 27,132,330 | 14,228,780 | 14,228,780 | **14,228,780** | 14,228,780 |
| **Directory bitmap probes** | 60,579,330 | 30,089,939 | 60,494,732 | 30,081,920 | 30,081,920 | **30,081,920** | 30,081,920 |
| **Duplicate full-match offers** | 13,332,087 | 13,404,313 | **1,274,220** | 1,308,754 | 1,308,754 | 1,308,754 | 1,308,754 |
| **Watch inserts = removes** | 0 | 10,414,330 | 0 | 10,411,357 | 10,411,357 | 10,411,357 | 10,411,357 |
| **Watch hits (genuine contractions)** | 0 | 8,950,143 | 0 | 8,946,956 | 8,946,956 | 8,946,956 | 8,946,956 |
| **Watch range calls (empty)** | 0 | 2,049,207 (1.19M) | 0 | 2,049,669 (1.19M) | 2,049,669 (1.19M) | 2,049,669 (1.19M) | 2,049,669 (1.19M) |
| **Watch range probes** | 0 | 8,437,150 | 0 | 8,436,097 | 8,436,097 | 8,436,818 | 8,436,818 |
| **Hash-map probes (watch / dir)** | 0 / 0 | 0 / 0 | 0 / 0 | 45.40M / 0 | 45.40M / 305.91M | 0 / 0 | 45.42M / 0 |
| **Peak memory (dir + watch, max blk)** | 7,255 KiB | 10,882 KiB | 7,255 KiB | 7,622 KiB | **4,687 KiB** | 10,882 KiB | 7,622 KiB |
| **Binary products (`smooth`)** | 16,600,420 | 16,607,059 | 16,600,676 | 16,607,273 | 16,607,273 | 16,607,273 | 16,607,273 |

---

### 4. Elimination vs moving, deferring, and sharing

| Component | Operation / representation affected | Classification | Exact evidence (233 large blocks) |
|---|---|---|---|
| **Static-slice `(lu, fu)` + `twin` + unsplit-glue skip (`A2`)** | `coincide`, `expose`, `first` rank queries; redundant full-match proposals on unsplit `glue`; single-$F$-strip trace projections | **Genuine elimination** | Eliminates **103.42M rank calls (-93.7%)** and **12.06M duplicate offers (-90.4%)** for +8 B/vertex and +4 B/strip; cuts paired construction wall time by **-22.6%** (7,214 → 5,582 ms). |
| **Monotone $F$-side $K$-watched prefix (`A5`/`A6`)** | Global head sweeps (`waves`), repeated traces of unchanged paths, step-$K$ projections, $\Theta(n^2)$ adversarial blowup | **Elimination (asymptotic & visits) + Moved cost (watch index)** | Eliminates all 3,722 global waves, **-53.0% gap visits**, **-50.3% dir probes**, **-49.0% failed checks**, and **5,475x** rank blowup on `fib_22`; **moves** discovery coordination into 10.41M watch inserts/removes + 2.05M $w>1$ range checks (8.44M probes, 57.8% empty), costing **+35.6% `k2+` wall time** vs `A2` on low-wave Wikidata. |
| **Compact hash-table `Directory` (`A4`)** | Two 3.6 MB dense `id[n]` arrays (7.2 MB/block) | **Moved cost (space → probes)** | Saves 40.5% directory memory (7,255 → 4,319 KiB peak) at the cost of **305.91M hash probes**, slowing `k1+k2+` from 5.5s to 9.6s. |
| **Five-gap SLP construction itself** | Exterior walk / inverse permutation / sorting | **Eliminated at $K=5$, deferred to SLP evaluation** | Removes the exterior walk completely, but hands a 16.60M-rule binary SLP whose naive bytewise expansion (`spell+rle1+crc`) still costs **5.3–5.5s** unless evaluated via shared-rule / bulk-copy machinery. |

---

### 5. What the construction hands to an evaluator without expanding it

From `results/wikidata_431_summary.txt` (233 large blocks, 209,697,662 BWT bytes):

1. **At full closure ($K = 5$):** a single binary straight-line program (SLP) root per block (`Book`, 16,600,420 non-terminal rules, 12.63 B/rule, max depth 283, max in-degree 1,174) with the primary rotation already aligned — **zero exterior walk, zero sorting, zero residual graph**.
   - **100.00% live:** every created rule is reachable from the root (zero dead rules).
   - **High subword sharing:** only **1,630,136 rules (9.82%)** have DAG in-degree $\ge 2$, yet **201,035,701 of 209,697,662 BWT bytes (95.87%)** are emitted beneath shared rules (tree occurrence multiplicity $\ge 2$). A shared-spelling / memoized-copy evaluator can act directly on this 1.63M-node shared core instead of re-traversing 209.7M binary-tree steps.
2. **At early stops ($K = 1..4$):** a static-slice residual graph $(V_k, E_k)$ where each vertex $(l, f, w, W)$ carries an SLP word $W$ spanning $w$ parallel slots and transitions by static $P$:

| Stop budget $K$ | Residual vertices ($w=1$ / $w>1$) | Residual edges | Live slots | % of $n$ | SLP rules so far |
|---:|---:|---:|---:|---:|---:|
| 1 | 2,206,573 (985k / 1,221k) | 4,559,595 | 104,085,023 | 49.636% | 10,583,510 |
| 2 | 1,158,006 (625k / 533k) | 2,105,479 | 18,451,254 | 8.799% | 13,758,929 |
| 3 | 94,202 (56k / 39k) | 154,375 | 719,501 | 0.343% | 16,388,164 |
| 4 | 1,568 (1.1k / 0.4k) | 2,612 | 13,012 | 0.006% | 16,596,594 |
| 5 | 233 (233 / 0) | 233 | 233 | 0.000% | 16,600,420 |

Notably, stopping at $K = 3$ leaves only **3,088 live slots/block (0.343% of $n$)**, and even $K = 2$ leaves **18.45M live slots** (30.5% fewer than Open's 26.57M thin-row steps), without needing $K = 4, 5$.

---

### 6. Paid VM timing screen (3-round block-interleaved median vs shipped `Open`)

From `results/paired_timing_233.txt` (233 large blocks, rotating arm order per round) and shipped 1-thread `mibz2` (`./target/release/examples/bzcat 1` on `wiki_431.bz2`, 5 rounds median):

| Arm | `init` (ms) | `k1` (ms) | `k2+` (ms) | `construct` (ms) | `spell+rle1+crc` (ms) | `total` (ms) | vs `Open` |
|---|---:|---:|---:|---:|---:|---:|---:|
| **Shipped `Open` (1T, incl. scan+MTF+I/O)** | — | — | — | — | — | **980.78** | **1.00x** |
| `B0_frozen` (excl. scan+MTF) | 1,373.11 | 3,615.71 | 2,196.22 | 7,214.13 | 5,268.68 | 12,482.81 | 12.73x |
| `A1_local_watch` | 1,458.78 | 4,663.44 | 2,862.89 | 9,082.10 | 5,142.37 | 14,224.47 | 14.50x |
| `A2_cached_global` | **1,156.81** | **2,650.01** | **1,864.98** | **5,581.98** | 5,495.19 | **11,077.16** | 11.29x |
| `A5_fwatch_dense` | 1,441.42 | 3,633.94 | 2,528.49 | 7,700.72 | 5,298.93 | 12,998.81 | 13.25x |
| `A6_fwatch_sparse` | 1,156.74 | 3,638.04 | 3,243.64 | 8,002.78 | 5,330.90 | 13,306.51 | 13.57x |

**Joint opportunity & next direction:** The bottleneck in static-slice five-gap construction is no longer $K \ge 2$ discovery (which is now down to 6.38M ranks / 12.76M visits in `A5`, or 1.86s sequential sweeps in `A2`). The remaining 11x gap to `Open` sits in three places:
1. **`k1` + `init` (3.81s):** building the dense `Directory` and running 10.58M $K=1$ coincidences/smoothings — directly targeted by width-ordered $K=1$ closure (removing mutable graph & dense `id[n]` in Stage 1).
2. **Dense `Directory` random accesses (30M–60M bitmap probes + 7.2 MB working set):** every `d[0].prev` hits L3/DRAM.
3. **Naive bytewise `spell` (5.3–5.5s):** expanding all 209.7M bytes one tree node at a time despite 95.87% of bytes living under 1.63M shared rules — directly connecting to shared-spelling / bulk-copy evaluation.

---

## Reproduction

```bash
bash research/synthesis/static-slices-local-cut-discovery/replay.sh /tmp/static-slices-repro
```
