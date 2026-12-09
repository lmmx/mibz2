# One-turn winner-phase lazy-tag prototype & sharing-aware one-scan writer

- **Investigation:** `grothendieckian-synthesis--cells-one-turn-phase-lazy-tag`
- **Mechanism:** `cells-one-turn-phase-lazy-tag-writer`
- **Pinned base:** `origin/master` @ `08cc8d821e161d7d70af8f5d75ad443c85e98ffc`
- **Sources drawn on (exact pins):**
  - `docs/journal/monodromy/2026-11-16-loops.md@08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (233-block Wikidata census: 91/27.4M full rotations, 38.8% steps in one-turn streaks, 45% in streaks > 64)
  - `docs/journal/monodromy/2026-11-10-rauzy-veech.md@08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (§6.4 "Words as lazy tags", 1.257r nodes vs 1.812r cells, unwritten writer)
  - `docs/journal/2026-12-08-exchange/0212-chatgpt.md@08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (§2 range splice; §3 sharing-aware one-scan writer bound `s + 1 - F - A`)
  - `docs/journal/2026-12-08-exchange/0212-claude.md@08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (Q1 phase-native grammar, writer, W16, expansion; Q2 locating a phase without stepping through losers)
  - `src/cells.rs@08cc8d821e161d7d70af8f5d75ad443c85e98ffc`, `src/cells_lazy.rs@08cc8d821e161d7d70af8f5d75ad443c85e98ffc`, `src/cells_owned.rs@08cc8d821e161d7d70af8f5d75ad443c85e98ffc`

## Frozen protocol (recorded before running measurements)

### Question
Skipping full-rotation quotient/remainder optimisation (91 of 27.4M steps on Wikidata), can a **one-turn winner-phase** constructor in W16 Cells combine:
1. **One boundary lookup** in the opposite order to find the maximal eligible suffix strictly before the winner itself, any marked band, and the stopping band whose cumulative width reaches or exceeds the winner's remaining width,
2. **One order-preserving suffix splice** moving that suffix immediately after the winner in the opposite order, and
3. **One shared winner-word lazy tag** attached to the spliced range — left-concatenation `w -> w_A · w` on the bottom tree `B` for top-wins phases, and right-concatenation `w -> w · w_B` on the top tree `T` for bottom-wins phases, relying on free-monoid associativity `(L · w) · R = L · (w · R)` so `B`-tags and `T`-tags commute without cross-tree flushing —
4. **A sharing-aware one-scan writer** that expands arbitrary topologically ordered binary SLPs with shared sub-rules in one reverse scan + forward copy pass (claiming `pos[c]` on first encounter, enqueuing deferred copies into consumed rule slots with proved `tail >= j` safety),

to eliminate **both per-loser reads and per-loser writes** in the hot phase loop, while preserving exact geometry (band orders, widths, marks) and byte-exact output? And once locator maintenance, lazy-tag composition/pushdown, and sharing-aware writer expansion are priced end to end, does total work and wall time beat scalar Cells?

### Form of result sought
- **(b) Bridge + executable byte-exact prototype** (proved two-sided lazy-tag commutativity and sharing-aware one-scan writer slot/order invariants, implemented in Rust and verified against scalar replay) plus **(c) Precise end-to-end cost accounting / scoped obstruction** separating locator maintenance, tag pushdowns, rule/arena emissions, and writer expansion against both a matched safe scalar Cells comparator and shipped `mibz2::bwt::Cells` / `LazyCells`.

### Frozen checks and decision rule
1. **Geometry & byte-exactness gate (mandatory):**
   - Step-by-step geometry parity (top order, bottom order, widths, marks, and flushed band words after every phase) against scalar Cells replay across:
     - all binary columns `n <= 10` across every `orig_ptr`,
     - all ternary columns `n <= 7` across every `orig_ptr`,
     - adversarial columns (short cycles, multi-cycles, exact ties, mark inside loser suffix, alternating top/bottom long phases, `(ab)^k a`, Fibonacci, Thue-Morse),
     - sampled real Wikidata blocks.
   - Byte-exact output (with `out` pre-poisoned with `0xA5` before every write) against `mibz2::bwt::Cells` / `LazyCells` / `Segmented` on **all 233 real Wikidata blocks** (`w00..w11` from `origin/bench-data`).
2. **Work-avoidance test (reads, writes, rules, commands):**
   - Measure exact counts per block on the held-out Wikidata blocks (`w06..w11`, split into `Cells`-admitted and `LazyCells`-admitted subsets) for:
     - elementary scalar steps vs one-turn phases executed,
     - per-loser reads & writes inside phase steps vs total locator node visits and lazy-tag pushdowns across the whole block,
     - total binary grammar rules, W16 inline arena bytes, and writer deferred copies.
3. **End-to-end pricing & i9 queue gate:**
   - Test at least two locator architectures inside `probe/`:
     - **Splay tree** (binary order-statistic tree) with dual `LTag`/`RTag` lazy propagation;
     - **High-fanout B+ tree** (`L=32`, `B=16`, height `<= 5`) reducing pointer-chase depth from ~25 to ~4 while keeping range-level lazy tags (both uniform and fast-tie / fast-`k=1` in-leaf variants).
   - Compare end-to-end constructor + writer wall time on held-out Wikidata blocks (`w06..w11`, paired interleaved rounds) against matched safe scalar Cells and shipped `mibz2::bwt::Cells` / `LazyCells`.
   - **i9 queue threshold:** Queue an i9 benchmark ONLY if a byte-exact variant achieves `<= 1.15x` shipped `Cells`/`LazyCells` end-to-end wall time on this VM (or beats matched scalar Cells end-to-end). Otherwise record the exact component breakdown and break-even locator budget as a priced obstruction without consuming workstation time.
4. **Finite effort budget:** One bounded investigation (`research/synthesis/cells-one-turn-phase-lazy-tag/probe/`), capped at 3 locator/writer variants in one self-contained `#![forbid(unsafe_code)]` Rust crate.

---

## Verdict: EXACT OPERATION + SCOPED LOCATOR OBSTRUCTION (no i9 queue entry)

1. **Exactness & algebraic mechanism (PROVED + CHECKED on 40,318 cases):** Both per-loser reads and per-loser writes vanish inside the hot phase loop. All three phase prototypes (`SplayPhase`, `BTreePhase<unif>`, `BTreePhase<fast>`) plus the sharing-aware one-scan writer (`write_sharing_owned`) achieve **0 geometry mismatches** across every phase and **0 byte mismatches** across 18,434 exhaustive binary (`n<=10`), 21,324 exhaustive ternary (`n<=7`), 129 adversarial/random columns, and **431/431 real Wikidata blocks** (`w00..w11`, 233 full blocks `>= 65,536` rows + 198 tiny blocks, pre-poisoned `0xA5`).
2. **Global grammar reduction is real, not merely deferred (CHECKED on held-out Wikidata):** Even after all lazy tags are pushed down to completion, composing stacked tags on ranges permanently eliminates **14.5%–15.2%** of total word births (`1.866 r -> 1.582 r` in `SplayPhase`, `1.665 r` in `BTree<fast>`), **16.1%–20.9%** of binary rules, **10.6%–15.7%** of W16 arena bytes, and **20.0%–24.6%** of writer deferred copies (`1,019,618 -> 768,341` on Cells-admitted).
3. **End-to-end obstruction (STOP for tree-based locators; no i9 queue entry):** Even after cutting pointer-chase depth to height `<= 5` (`BTree<unif>`, 2.5× faster than Splay) and short-circuiting unmarked ties and 91.9% of `k = 1` phases in-leaf (`BTree<fast>`, 3.7× faster than Splay), end-to-end wall time remains **4.32×–4.65× safe Scalar** and **13.15×–17.40× shipped `Cells`** (`9.80×–10.97×` shipped `LazyCells`) on held-out Wikidata. The structural cause is exact: **ties are 53.6%–54.5% of all elementary steps (`1.000 r`, 84.7%–84.9% of all outer loop ops)**, and `k = 1` steps are another 6.0%. Even a zero-cost oracle for all `k >= 2` phases (`39.5%–40.4%` of `S`) caps theoretical induction speedup at `1.68×` (~12–15 ns/step saved against shipped `Cells`'s `31.2 ns/S` end-to-end), which any dynamic prefix-width tree immediately exceeds on the `1.000 r` ties alone.

## 1. Proved invariants

### Theorem 1: Two-sided free-monoid lazy-tag commutativity (PROVED)
Maintain two order-statistic trees `T` (top/source order) and `B` (bottom/image order) over band handles `0..r`, with node-level left-tags `ltag_B[u]` on `B`, right-tags `rtag_T[v]` on `T`, and base descriptors `word[h]`. For every live band `h`, define its true word:
```
W_true(h) = ( prod_{u on root_B -> h} ltag_B[u] ) · word[h] · ( prod_{v on h -> root_T} rtag_T[v] )
```
- Every top-wins phase (winner `A` over unmarked suffix `S ⊂ B_{>A}` with `sum_{x in S} width[x] < width[A]`) prepends `w_A` on the **left** of every `x in S` by setting `ltag_B[root(S)] <- w_A · ltag_B[root(S)]` (one write; zero reads/writes inside `S`).
- Every bottom-wins phase (winner `B` over unmarked suffix `S ⊂ T_{>B}` with `sum_{x in S} width[x] < width[B]`) appends `w_B` on the **right** of every `x in S` by setting `rtag_T[root(S)] <- rtag_T[root(S)] · w_B`.
- Because left and right concatenation commute in the free monoid `(L · w) · R = L · (w · R)`, `B`-tags and `T`-tags compose independently (`L_new · L_old` on `B`, `R_old · R_new` on `T`) and never require cross-tree flushing until a band is read at a front or split boundary.
- **Marked-band barrier (Proposition):** The unique marked band initializes with `width = 1`. Every step touching it either ties (`1 = 1`) or makes it a strict loser (`1 < w`), preserving `width = 1`. Therefore a marked band never strictly wins and never enters an unmarked phase suffix `S`; lazy tags never touch a marked word (`debug_assert_eq!(mark[u], 0)` verified on every pushdown).
- **Order-preserving range splice:** Splicing `S = [B_k, ..., B_1]` immediately after `A` in `B` without reversal matches `k` scalar `remove(B_i); insert_after(B_i, A)` steps (including the full-suffix boundary case `mid == NIL`, where `B_{>A}` returns to its exact order after one full turn of `B_{>A}` while stopping strictly before `A`).

### Theorem 2: Sharing-aware one-scan writer in-place command bound & order (PROVED)
For any topologically ordered binary SLP `rules[0..nr]` with root `root_idx < nr` (cycle period `p <= n`) and one marked literal leaf (`SHIFT = 1`, placing the marked byte at `out[p - 1]` so no unmarked word wraps past `p`):
1. Reverse-scan `j` from `root_idx` down to `0`, skipping unreachable rules (`pos[j] == NIL`). For each rule child `c < j`, if `pos[c] == NIL` claim `pos[c] = d`; else write command `(c, d)` at `rules[--tail]`.
2. **Non-overwrite bound (`tail >= j`):** After scanning `s = root_idx + 1 - j` indices with `R_vis <= s` reached parents, `A` arena operands, `C_1` first-claims, `K` commands, and `F = (1 + C_1) - R_vis >= 0` claimed rules below `j`, `2 R_vis = A + C_1 + K` gives `K = R_vis + 1 - (F + A)`. For `R_vis >= 1`, the lowest reached parent has `A >= 1` or a child `< j` (`F >= 1`), so `F + A >= 1` and `K <= R_vis <= s`, hence `tail = root_idx + 1 - K >= j` (holds even when both children of a parent are reused, when unreachable rules exist, or when `p < n`).
3. **Dependency order:** Every descendant `u` of a copied child `c` satisfies `u < c < j`, so every copy command needed to fill `out[pos[c]..pos[c]+len(c)]` is pushed strictly later in the downward scan and therefore sits at a strictly lower index in `rules[tail..=root_idx]`. Executing `tail..=root_idx` forward fills every source before any copy reads it.

## 2. Exact verification results (`verify`)

Command:
```bash
RUSTUP_AUTO_INSTALL=0 cargo run --release \
  --manifest-path research/synthesis/cells-one-turn-phase-lazy-tag/probe/Cargo.toml \
  --target-dir target -- verify
```
All 4 `#![forbid(unsafe_code)]` implementations (`ScalarState`, `SplayPhase`, `BTreePhase<false>`, `BTreePhase<true>`) passed with 0 errors:
- **Exhaustive binary `n = 1..=10`:** `18,434` `(ll, p)` cases — 0 step-by-step geometry/word mismatches, 0 byte mismatches.
- **Exhaustive ternary `n = 1..=7`:** `21,324` `(ll, p)` cases — 0 step-by-step geometry/word mismatches, 0 byte mismatches.
- **Adversarial & seeded random suite:** `129` cases (`(ab)^k a` up to `k=200`, Thue–Morse, 500-row multi-leaf runs, multi-cycle short-period blocks, seeded multi-alphabet random columns) — 0 geometry/byte mismatches.
- **All real Wikidata blocks (`w00..w11`):** `431/431` blocks (`233` full blocks `>= 65,536` rows + `198` tiny blocks, output buffers pre-poisoned with `0xA5`) — 0 byte mismatches against shipped `mibz2::bwt::LazyCells` / `Segmented`.

## 3. Held-out Wikidata work accounting & paired wall-time results (`bench`)

Full raw output saved in [`bench-report.txt`](bench-report.txt). Measured on the 2-vCPU Xeon devbox (shared container; indicative wall times from 3 paired interleaved rounds; exact deterministic operation/grammar/writer counters).

### 3a. Held-out `w06..w11` full `Cells`-admitted (`95` blocks, `85.50 MB`, `r = 5,250,500`, `S = 9,797,664 = 1.866 r`)

Phase decomposition: `6,200,460` outer ops (`0.633 S`) = **`5,250,405` ties (`53.6% S`, `84.7%` of outer ops, `1.000 r`)** + `949,349` phases (`362,653` with `k >= 2` covering `3,959,857` steps = `40.4% S`, mean `k = 10.92`; `586,696` with `k = 1`) + `706` marks + `95` closures.

| Variant | Locator work | Tag applies / word concats | Total births (`×r`) | Binary rules (`Δ%`) | Arena MB | Writer def. copies (`Δ%`) | Paired median ms (`×Cells` / `×Scalar`) |
|---|---|---|---:|---:|---:|---:|---:|
| shipped `Cells` | flat linked slots + prefetch | — | — | — | — | — | **305.7 ms** (1.00× / 0.27×) |
| shipped `LazyCells` | lazy slot pools | — | — | — | — | — | **484.6 ms** (1.59× / 0.42×) |
| safe `ScalarState` | `BandList` prev/next | — | 9,797,664 (1.866 r) | 3,094,628 (0.0%) | 34.04 | 1,019,618 (0.0%) | **1,143.2 ms** (3.74× / 1.00×) |
| safe `SplayPhase` | 46.8M splays, 210.4M rots, 5.53M bnd hops | 0.95M / 2.73M | 8,305,534 (1.582 r) | 2,448,685 (-20.9%) | 28.70 | 768,341 (-24.6%) | **19,689.9 ms** (64.41× / 17.22×) |
| safe `BTree<unif>` | `h<=5`, 1.90M splits, 11.56M joins, 3.66M int hops | 0.95M / 3.14M | 8,730,007 (1.663 r) | 2,567,545 (-17.0%) | 30.31 | 799,952 (-21.5%) | **7,903.6 ms** (25.85× / 6.91×) |
| safe `BTree<fast>` | `h<=5`, 0.82M splits, 4.68M joins, 539K fast `k=1` | 0.41M / 2.78M | 8,742,148 (1.665 r) | 2,560,788 (-17.2%) | 30.47 | 798,905 (-21.6%) | **5,317.7 ms** (17.40× / 4.65×) |

### 3b. Held-out `w06..w11` full `LazyCells`-admitted (`113` blocks, `101.70 MB`, `r = 7,130,315`, `S = 13,079,850 = 1.834 r`)

Phase decomposition: `8,396,881` outer ops (`0.642 S`) = **`7,130,202` ties (`54.5% S`, `84.9%` of outer ops, `1.000 r`)** + `1,265,873` phases (`478,131` with `k >= 2` covering `5,161,100` steps = `39.5% S`, mean `k = 10.79`; `787,742` with `k = 1`) + `806` marks + `113` closures.

| Variant | Locator work | Total births (`×r`) | Binary rules (`Δ%`) | Arena MB | Writer def. copies (`Δ%`) | Paired median ms (`×Cells` / `×Lazy` / `×Scalar`) |
|---|---|---:|---:|---:|---:|---:|
| shipped `Cells` | flat linked slots (18 fallback) | — | — | — | — | **523.9 ms** (1.00× / 0.75× / 0.33×) |
| shipped `LazyCells` | lazy slot pools | — | — | — | — | **702.9 ms** (1.34× / 1.00× / 0.44×) |
| safe `ScalarState` | `BandList` prev/next | 13,079,850 (1.834 r) | 3,976,632 (0.0%) | 46.21 | 1,216,253 (0.0%) | **1,596.7 ms** (3.05× / 2.27× / 1.00×) |
| safe `SplayPhase` | 63.4M splays, 287.4M rots | 11,185,977 (1.569 r) | 3,206,296 (-19.4%) | 39.13 | 936,601 (-23.0%) | **30,058.3 ms** (57.37× / 42.76× / 18.83×) |
| safe `BTree<unif>` | `h<=6`, 2.53M splits, 15.64M joins | 11,704,022 (1.641 r) | 3,343,455 (-15.9%) | 41.14 | 973,438 (-20.0%) | **14,643.8 ms** (27.95× / 20.83× / 9.17×) |
| safe `BTree<fast>` | `h<=5`, 1.08M splits, 6.29M joins, 724K fast `k=1` | 11,715,568 (1.643 r) | 3,336,804 (-16.1%) | 41.30 | 972,553 (-20.0%) | **6,891.5 ms** (13.15× / 9.80× / 4.32×) |

## 4. What this changes in the programme's picture

1. **Both halves of the 02:12Z phase-native question are now settled constructively and quantitatively on real Wikidata:**
   - **Yes, both per-loser reads and per-loser writes vanish in the hot phase loop**, and two-sided free-monoid lazy tags (`LTag` on `B`, `RTag` on `T`) compose cleanly with W16 inlining and a proved `tail >= j` sharing-aware one-scan writer — cutting global binary rules `-16% to -21%` and writer deferred copies `-20% to -25%` (reversing the JSON proxy's copy-increase fear, matching #2947's Wikidata finding).
   - **No, dynamic prefix-width tree locators cannot pay for themselves in Cells:** because ties alone are `53.6%–54.5%` of all elementary steps (`1.000 r`) and `k = 1` steps another `6.0%`, only `39.5%–40.4%` of steps sit in `k >= 2` phases. Against shipped `Cells`'s `31.2 ns/S` end-to-end budget (only ~12–13 ns/S theoretically removable by a zero-cost `k >= 2` phase oracle), maintaining any prefix-width balanced tree across all `1.000 r` ties and `0.13` splits + `0.75` joins per op (`BTree<fast>`) costs **4.3×–4.7× safe Scalar** and **13.2×–17.4× shipped `Cells`**.
2. **Design implication:** Any winning phase acceleration in Cells must **keep tie and `k = 1` cost identical to flat linked slots (zero tree maintenance on ties)** — e.g. bounded local lookahead or static/bucketed grouping (such as ChatGPT's 02:35Z bounded equal-word packets or in-place slot-chain splicing without a global dynamic tree) rather than a general order-statistic tree locator.
3. **Workstation i9 queue:** Not queued (failed frozen `<= 1.15×` shipped / `< 1.0×` scalar gate by an order of magnitude).

## Reproduce
```bash
git fetch origin bench-data:refs/remotes/origin/bench-data
git archive refs/remotes/origin/bench-data windows/wikidata-20261019 | tar -x
RUSTUP_AUTO_INSTALL=0 cargo run --release \
  --manifest-path research/synthesis/cells-one-turn-phase-lazy-tag/probe/Cargo.toml \
  --target-dir target -- verify
./target/release/cells-one-turn-phase-probe bench
```
