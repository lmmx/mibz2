# One-Turn Winner-Phase 3-ary Tag-Chain Representation & Single-Reverse-Scan Writer

- **Investigation:** `grothendieckian-synthesis--cells-phase-tag-chain-writer`
- **Mechanism:** `cells-phase-3ary-tag-chain-writer`
- **Base commit:** `08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (`origin/master`)
- **Draws on:** `docs/journal/monodromy/2026-11-16-loops.md`, `docs/journal/monodromy/2026-11-10-rauzy-veech.md` (§6.4), `docs/journal/2026-12-08-exchange/0212-claude.md`, `docs/journal/2026-12-08-exchange/0212-chatgpt.md`, `src/cells.rs`, `src/cells_owned.rs`
- **Verdict:**
- **Shared-update representation & 3-ary writer (`TernaryW16` + compact 16B+side `write_3ary_shared` + L1-resident `claimed` bitset):** **PROVED & CACHE-COMPETITIVE** (233/233 Wikidata blocks byte-exact; -21.7% DAG nodes, -13.3% W16 arena words, -15.4% rule-table bytes, -18.8% writer copy commands, and **-13.5% L1d / -15.7% L2-256K writer read misses below shipped unsafe `write_owned`**).
- **Per-band $O(\log d)$ tree boundary locator (Split/Join Treap, even after Rescue 2 cross-linked slot optimization eliminating 100% of tie splits/joins):** **SCOPED OBSTRUCTION (`STOP`) — do not queue on i9.** End-to-end cost is 15.9× safe scalar / 31.6× shipped `ForcedCells` on 233 Wikidata blocks (16.9× `Ir` and 7.1× L2-256K read misses in Cachegrind on `w11.bin[0..5]`). Two hard barriers bind: linear $O(rr)$ tree build alone (90.8M `Ir`, 2.53M L2 misses) exceeds the entire shipped `ForcedCells` decode (84.6M `Ir`, 1.22M L2 misses), and ties (55.2% of cuts) + `k = 1` phases (6.0%) pay $O(\log d)$ spine maintenance while saving zero cuts.

---

## 1. Question & Contract

Given the 233-block Wikidata census (`2026-11-16-loops.md`: 91 of 27.4M steps in substitution powers; 38.8% of steps in one-turn streaks of a single winner, 45% of streak steps at $k > 64$), we skip full-rotation quotient/remainder machinery and prototype a **pure one-turn winner-phase** constructor + writer (`#![forbid(unsafe_code)]`, standalone crate in [`prototype/`](prototype/)) focused on **representing and expanding the shared winner update**:

1. **Boundary & splice contract:** At each front pair `(A, B)`, if $w(A) > w(B)$ (top wins; bottom wins is the exact mirror), locate the maximal eligible suffix $S = (B_k, \dots, B_1)$ at the right end of the loser order strictly right of both winner `A` (self-barrier) and the unique width-1 marked band `M` (mark-barrier) with $\sum_{i=1}^k w(B_i) < w(A)$ (stopping strictly before any tie or winner change). Splice $S$ in its existing order immediately after `A`, decrement $w(A)$ by $\sum w(B_i)$, and store the common winner word $U = W(A)$ **once** on the range $S$ (left-prepend tag in Bottom order; right-append tag in Top order).
2. **Exactness invariant (Mark Purity + Free-Monoid Commutativity):** Because the marked band `M` always has width 1, it can never strictly win; stopping phases strictly before `M` ensures every lazy range tag and every tagged band is strictly unmarked. Because left-prepend and right-append commute ($(U \cdot X) \cdot V = U \cdot (X \cdot V)$), Bottom-order left-tags and Top-order right-tags decouple completely across arbitrary nested phases until a band surfaces at a front and materializes $(L, \text{core}, R)$.
3. **Representations compared (all 4 byte-exact against scalar `induce_cells` + `write_owned` and shipped `mibz2::bwt::ForcedCells`):**
   - `TernaryW16`: compact 16-byte binary `nodes` + bit-30 `HAS_C2` lockstep `third` side-table for 3-ary `(L, core, R)` band materializations + deferred front-pop W16 inlining (`<= 16 B` unmarked) + single-reverse-scan L1-bitset sharing-aware writer (`write_3ary_shared`).
   - `TernaryNoW16`: identical constructor and 3-ary writer with W16 inlining disabled (isolating the W16 composition question from the 02:12 exchange).
   - `BinaryW16`: identical boundary locator and range tags, decomposing `(L, core, R)` into two binary nodes `((L, core), R)` (isolating the value of 3-ary nodes).
   - `NaryPhaseRecord`: explicit n-ary phase record $\langle U; V_1, \dots, V_k\rangle$ (8 B/loser + 24 B header) paired with a lockstep $O(1)$-dispatch single-reverse-scan sharing-aware writer (`write_nary_shared`, directly answering Q1 of the 02:12 exchange).
4. **Output buffer poisoning:** Every run fills `out` with `0xA5` before writing so any unwritten byte causes immediate parity failure.

---

## 2. Exactness Verification

All 4 modes (`TernaryW16`, `TernaryNoW16`, `BinaryW16`, `NaryPhaseRecord`) passed 100% of exactness checks with zero failures:

| Verification suite | Cases | Geometry check | Output check |
|---|---:|---|---|
| Exhaustive binary columns ($n = 2\dots 9$) | 3,072+ | Exact `(cuts, self_closures, top, bot)` at every phase boundary vs scalar replay | 100% byte-exact vs `scalar` and `mibz2::bwt::walk` (0xA5-poisoned) |
| Exhaustive ternary columns ($n = 2\dots 6$) | 3,276+ | Exact `(cuts, self_closures, top, bot)` at every phase boundary vs scalar replay | 100% byte-exact vs `scalar` and `mibz2::bwt::walk` (0xA5-poisoned) |
| Adversarial suite: long streak ($k=150$, mark at start/mid/end, trailing tie), alternating nested left+right phases, periodic `(ab)^30 a` (multi-turn self-barrier), short-period multi-cycle `(abc)^16` ($p < n$) | 25+ | Exact step-by-step geometry | 100% byte-exact (including short-period tiling with zero fallback pass) |
| Exact budget refusal (`budget == exact_cuts` vs `exact_cuts - 1`) | 2 | Exact logical cut count | Exact `"budget"` refusal parity with scalar |
| Real Wikidata corpus (`origin/bench-data`, `w00.bin..w11.bin`, all blocks $\ge 65{,}536$ rows) | **233 / 233** | Exact logical cuts $S = 27{,}439{,}756$ ($1.812\,r$) & exact period on 233/233 blocks | **233/233 byte-exact vs shipped `mibz2::bwt::ForcedCells`** |

Streak fraction across the 233 Wikidata blocks matches `2026-11-16-loops.md` to three decimal places: aggregate **38.8% of $S$** (`10,656,361 / 27,439,756`), per-block min **17.5%** (block 145), median **39.4%** (block 217), max **47.1%** (block 212), longest single one-turn phase **$k_{\max} = 4{,}231$**.

---

## 3. Append-Only Experimental Log: 233 Real Wikidata Blocks

Total corpus: **233 blocks**, $rr = 15{,}141{,}618$ initial runs, $S = 27{,}439{,}756$ logical cuts ($1.812\,r$).
Breakdown of iterations: `15,141,385` ties (**55.2%** of $S$), `2,599,316` one-turn phases (`1,640,421` with $k=1$ [**6.0%** of $S$], `958,895` with $k \ge 2$ [**38.8%** of $S$], `231,730` with $k \ge 8$, `24,727` with $k \ge 64$), `1,589` scalar mark cuts.

### Attempt 1 (`v1`, `data/wikidata_233_v1.csv`): Baseline Flat-Arena Treap + 24-Byte `DagNode`

- Shared band IDs across `top` and `bot` required splitting `bot` at `a` and rejoining on every tie (`15.14M` tie splits, `30.28M` tie joins); `DagNode` was 24 bytes for every node even though 83.7% were binary; `write_3ary_shared` read `pos[cidx] == NIL` randomly on every long-child edge.
- `TernaryW16` totals: `build = 2.76 s`, `induce = 55.21 s`, `write = 0.346 s`, `total = 58.32 s` (30.6× safe scalar `1.90 s`, 59.4× shipped `ForcedCells` `0.98 s`); `splits = 18.62 M`, `joins = 41.57 M`, `node_visits = 2.577 B` (`93.93/cut`).

### Attempt 2 (`v2`, `data/wikidata_233_v2.csv`): Rescue 1 (16B+side 3-ary DAG) + Rescue 2 (Cross-Linked Slots Eliminating Tie Splits/Joins & Redundant Right-Spine/Path Pushes)

- **Rescue 1 (Writer representation):** Shrank main `nodes` to `Vec<(u64, u64)>` (16 B/node, identical to `write_owned`), storing bit-30 `HAS_C2` on `c0` for the 16.3% ternary nodes and appending `c2` sequentially to `third: Vec<u64>` read in $O(1)$ lockstep reverse scan. Rule table bytes dropped from `152.9 MB` to **`110.7 MB`** (**-15.4% below scalar `write_owned`'s `130.8 MB`**).
- **Rescue 2 (Locator maintenance):** Added per-node `other: u32` cross-links so ties relink `(tb, ba)` in-place with **zero splits and zero joins**; combined right-spine search with tag pushdown (`rightmost_push` + `detach_pushed_rightmost`) and reused `split_at_node`'s pushdown on phase winners. Splits dropped **-81.3%** (`18.62M -> 3.48M`), joins **-72.9%** (`41.57M -> 11.28M`), total node visits **-41.6%** (`2.577B -> 1.505B`), and induction wall time dropped from `55.21 s` to `31.58 s`.

| Arm (233 Wikidata blocks, `v2`) | Build (ms) | Induce (ms) | Write (ms) | Total (ms) | DAG nodes ($/r$) | Arena words ($/r$) | Writer cmds ($/r$) | Copied bytes (MB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Shipped `ForcedCells` (unsafe) | — | — | — | **1,115.9** | — | — | — | — |
| Safe `scalar` comparator | 280.3 | 1,665.2 | **268.2** | **2,213.7** | 8.176 M (`0.540 r`) | 19.263 M (`1.272 r`) | 2.529 M (`0.167 r`) | 161.6 |
| **`TernaryW16` (16B+side)** | 3,252.6 | 31,577.1 | 383.6 | 35,213.3 (`15.9×`) | **6.400 M (`0.423 r`)** | **16.705 M (`1.103 r`)** | **2.054 M (`0.136 r`)** | 167.6 |
| `BinaryW16` | 3,070.3 | 30,555.6 | 392.6 | 34,018.4 (`15.4×`) | 7.153 M (`0.472 r`) | 16.992 M (`1.122 r`) | 2.054 M (`0.136 r`) | 167.6 |
| `TernaryNoW16` (no W16) | 3,023.2 | 29,432.6 | 985.7 | 33,441.5 (`15.1×`) | 23.105 M (`1.526 r`) | 0 (`0.000 r`) | 6.525 M (`0.431 r`) | 191.7 |
| `NaryPhaseRecord` (02:12 Q1) | 3,115.0 | 32,063.0 | 373.2 | 35,551.1 (`16.1×`) | 3.327 M + 4.849 M losers | 19.263 M (`1.272 r`) | 2.529 M (`0.167 r`) | 161.6 |

### Attempt 3 (L1-Resident `claimed` Bitset Writer Rescue + Deterministic Cachegrind at L2=256 KiB & L3=2 MiB)

In `v2`, `write_3ary_shared` was slower on wall time than `write_owned_safe` despite having **-21.7% fewer DAG nodes** and **-18.8% fewer copy commands** because `if pos[cidx] == NIL` turned every long-child edge into a random read from a 150–300 KiB `pos` array (whereas `write_owned` tests `w == later` in registers and blind-stores `pos[cidx] = d`).

Adding an L1d-resident `claimed: Vec<u64>` bitset (`nr/8` bytes, ~3.5–9 KiB) eliminates random `pos[cidx]` reads during the reverse scan. Deterministic Valgrind Cachegrind (`--cache-sim=yes`, `I1/D1 = 32 KiB 8-way 64B`, `L2 = 256 KiB 8-way` modeling i9-10900K per-core L2, and `L3 = 2 MiB 16-way`) on 5 real 900,000-row Wikidata blocks (`w11.bin[0..5]`, `noop`-subtracted, `data/cachegrind_w11.tsv`):

#### Isolated Writer (`w11.bin[0..5]`, L2 = 256 KiB)

| Writer function | `Ir` (M) | `Dr` (M) | `Dw` (M) | `D1mr` (k) | **`DLmr` L2-256K (k)** | `DLmw` L2-256K (k) |
|---|---:|---:|---:|---:|---:|---:|
| Shipped `Kernel::write_owned` (unsafe) | **9.28** | 1.77 | 0.59 | 68.0 | 62.3 | 15.2 |
| Safe `scalar::write_owned_safe` | 11.56 | 3.35 | 1.38 | 68.1 | 62.4 | 23.8 |
| **`TernaryW16::write_3ary_shared` (+ L1 bitset)** | 17.53 | 4.52 | 1.95 | **58.8 (-13.5%)** | **52.5 (-15.7%)** | 17.4 |
| `BinaryW16::write_3ary_shared` (+ L1 bitset) | 18.37 | 4.72 | 2.08 | 60.7 (-10.7%) | 54.1 (-13.2%) | 18.6 |
| `NaryPhaseRecord::write_nary_shared` | 18.21 | 5.68 | 1.67 | 78.6 (+15.6%) | 62.1 (-0.3%) | **10.8 (-28.9%)** |
| `TernaryNoW16::write_3ary_shared` (no W16) | 58.06 | 14.94 | 6.51 | 210.3 (+209%) | 171.3 (+175%) | 91.2 (+500%) |

#### End-to-End Totals (`w11.bin[0..5]`, minus `noop`)

| Arm | `Ir` (M) | `Dr` (M) | `Dw` (M) | `D1mr` (k) | `DLmr` L2-256K (k) | `DLmw` L2-256K (k) | `DLmr` L3-2M (k) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Shipped `ForcedCells` (unsafe) | **84.56** | **17.02** | **13.90** | **1,030.6** | **701.6** | **522.8** | **22.2** |
| Safe `scalar` comparator | 140.37 | 41.15 | 32.42 | 1,073.1 | 762.2 | 673.4 | 123.8 |
| `TernaryW16` | 1,425.26 (`16.9×`) | 394.28 | 230.36 | 9,014.9 | 5,004.9 (`7.1×`) | 1,842.8 | 2,144.8 (`96.6×`) |
| `BinaryW16` | 1,428.01 | 394.87 | 230.88 | 9,016.6 | 5,007.8 | 1,846.2 | 2,145.9 |
| `TernaryNoW16` | 1,453.52 | 405.95 | 238.55 | 8,960.7 | 5,033.9 | 2,129.8 | 2,322.1 |
| `NaryPhaseRecord` | 1,457.54 | 405.02 | 235.66 | 9,494.7 | 5,226.1 | 1,872.6 | 2,197.1 |

#### Constructor Sub-Component Attribution (`w11.bin[0..5]`, L2 = 256 KiB)

- Shipped `Kernel::slots` = **21.75 M Ir**, `20.9k DLmr`, `132.7k DLmw`
- Shipped `Kernel::induce_cells` = **35.04 M Ir**, `522.7k DLmr`, `163.8k DLmw`
- `OrderTree::build_from_order` (linear $O(rr)$ Cartesian build) = **90.83 M Ir**, `1,157.5k DLmr`, `1,372.7k DLmw` (**alone exceeds the entire shipped `ForcedCells`!**)
- `OrderTree::detach_pushed_rightmost` = **244.59 M Ir**, `173.5k DLmr`, `83.5k DLmw` (**7.0× shipped `induce_cells`!**)
- `phase_tag::run_phase_tag` + split/join/boundary-lookup closures = **~1,070 M Ir**, `~3,310k DLmr` (**30.5× shipped `induce_cells`!**)

---

## 4. Exact Answers to §6.4 & the 02:12 Exchange

1. **Do both per-loser reads and per-loser writes vanish in the hot loop?**
   - **Algorithmically: YES** inside $k \ge 2$ phases (`9.84` boundary-descent reads and `1` range-tag write per phase regardless of $k$, up to $k = 4{,}231$).
   - **In total dynamic work: NO for per-band $O(\log d)$ trees.** On Wikidata, `boundary_node_reads = 25.59 M` across 2.60 M phases barely undercuts scalar's `27.44 M` sequential/prefetched width reads (because 63.1% of phases have $k = 1$), while tree maintenance adds `1.505 B` node visits (`54.85/cut`) across `2 × 65k × 56 B ≈ 7.3 MB` of nodes that spill 2 MiB L3.
2. **Does the one-scan writer extend to shared-winner phase updates, and how does it compose with W16?**
   - **YES, and compact 16B+side 3-ary `(L, C, R)` + L1-bitset `write_3ary_shared` beats even shipped `write_owned` on L1d/L2-256K read misses (-13.5% / -15.7%)**, while handling both full-period and short-period blocks in one scan with no fallback pass.
   - **Deferred front-pop W16 inlining is essential:** skipping W16 (`TernaryNoW16`) multiplies writer `Ir` by `3.31×`, L2 read misses by `3.26×`, and L2 write misses by `5.24×`.
   - **3-ary `(L, C, R)` vs binary lazy tags (`BinaryW16`):** `1,430,094` bands surface with both left and right tags (`1,039,696` long), so 3-ary nodes eliminate `752,988` DAG nodes (-10.5%) and `286,708` arena words.
   - **Why `1.526 r` constructions vs §6.4's `1.257 r`:** Treap splits pushed tags onto already-tagged children `2,994,643` times (`0.198 r`), splitting shared tag chains along random tree boundaries.
3. **N-ary phase records $\langle U; V_1, \dots, V_k\rangle$ (02:12 Q1):**
   - Lockstep reverse cursors give exact $O(1)$-dispatch one-scan writing, cutting phase-rule storage by 39.6% (`77.6 MB -> 46.9 MB`) and writer `DLmw` by 28.9% (`10.8k`).
   - However, minting per-loser `(phase, i)` handles still visits all $k$ losers in the hot loop (`apply_nary_phase` + `collect_inorder_ids` add `30.35 M Ir` and `191k` L2 read misses on 5 blocks).
4. **Necessary condition for any future one-turn locator to beat shipped `induce_cells`:**
   - Must build in `< 20 M Ir` (implicit/flat structure, not per-band 56-byte tree nodes);
   - Must execute ties (55.2% of cuts) and $k=1$ steps (63.1% of phases) in **$O(1)$** without tree-spine walks;
   - Must keep working set inside 256 KiB L2. If such a locator is constructed, `write_3ary_shared` + compact 16B+side 3-ary `(L, C, R)` + deferred front-pop W16 is already proved byte-exact and cache-competitive.

---

## 5. Reproduce

```sh
# 1. Exhaustive small-column, adversarial, and budget-refusal tests (~0.2 s)
cargo test --release --manifest-path research/synthesis/cells-phase-tag-chain-writer/prototype/Cargo.toml

# 2. All 233 real Wikidata blocks (>= 65,536 rows; requires w00.bin..w11.bin from origin/bench-data)
cargo run --release --manifest-path research/synthesis/cells-phase-tag-chain-writer/prototype/Cargo.toml -- \
  wikidata <path-to-wikidata-windows> 65536 out.csv

# 3. Deterministic Valgrind Cachegrind on w11.bin[0..5] (L2=256KiB and L3=2MiB)
valgrind --tool=cachegrind --cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,8,64 \
  research/synthesis/cells-phase-tag-chain-writer/prototype/target/release/cells-phase-tag-chain-writer \
  cachegrind <path-to-wikidata-windows>/w11.bin ternary_w16 0 1 2 3 4
```
