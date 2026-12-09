# One-Turn Winner-Phase Prototype: Right-Finger O(log k) Boundary Locator, W16-Folded Lazy Tags, and Two-Chain 4-ary Writer

- **Investigation:** `grothendieckian-synthesis--cells-right-finger-phase-locator`
- **Mechanism:** `cells-right-finger-boundary-locator-and-w16-tag-writer`
- **Base:** `origin/master` `03a69071a9` (9 December 2026)
- **Draws on (provenance only):**
  - `docs/journal/monodromy/2026-11-16-loops.md@03a69071a9` (one-turn streaks = 38.8% of steps, 91 substitution-power steps in 27.4 M, unwritten writer)
  - `docs/journal/monodromy/2026-11-10-rauzy-veech.md@03a69071a9` (§6.4 words as lazy tags: 1.257 r nodes, unwritten 4-ary writer)
  - `docs/journal/2026-12-08-exchange/0212-chatgpt.md@03a69071a9` (order-preserving suffix splice, sharing-aware one-scan writer command bound $C \le s + 1 - F - A$)
  - `docs/journal/2026-12-08-exchange/0212-claude.md@03a69071a9` (02:12 Q1 W16 composition & writer expansion, Q2 boundary lookup)
  - `src/cells.rs@03a69071a9` and `src/cells_owned.rs@03a69071a9` (shipped `ForcedCells` / `ForcedLazyCells` comparator)
- **Verdict:** **SCOPED STOP** for tree-based one-turn boundary locators as a replacement for `induce_cells` (no i9 queue submission: best end-to-end rescue is `28.0×` slower in wall time and `15.1×` higher in Cachegrind `Ir` than shipped eager `ForcedCells` on the 233 real Wikidata blocks); **POSITIVE REUSABLE RESULT** on the writer and representation side (`write_owned_shared` with W16 folding matches shipped `write_owned` at `1.06× Ir` with in-place command `min_slack = 3 >= 0` across all 233 blocks, and `fourary_w16` builds the unwritten §6.4 4-ary writer achieving `1.274 r` word nodes and `1.23× Ir`).

## 1. Question & Scope

Skip optimising full rotations (the 233-block Wikidata census shows only 91 power steps in 27.4 M, and our exact boundary census confirms only **74 self-limit stops in 27,439,756 cuts**). Instead, test whether a byte-exact one-turn winner-phase prototype can make **both per-loser reads and per-loser writes disappear in the hot loop**, and price locator maintenance, tag pushdown/composition, writer expansion, and end-to-end constructor cost separately against unmodified shipped Cells (`ForcedCells` and `ForcedLazyCells`):

1. **Boundary locator (`right_finger_phase.rs.txt`):** A 32-byte/node flat-arena parent-pointer treap (two nodes per cache line, $O(r)$ linear Cartesian-tree build, `width` + 1-bit `is_marked` / `has_mark` packed into `u32` because $n < 2^{24}$). Locates the stopping band via a **Right-Finger $O(\log k)$ climb** up the right spine from `tail` (where every ancestor has `cur` as its right child) followed by a single subtree descent, bounded by $\text{limit} = \min(w_{\text{winner}} - 1, \text{right\_mass}(\text{winner}))$ so one lookup simultaneously stops strictly before ties, winner flips, the unique marked band, and self. Compares Right-Finger climb (`finger_w16`) directly against Root-Down $O(\log r)$ descent (`rootdown_w16`) on the identical tree.
2. **Shared-update representation & writer (`right_finger_phase.rs.txt` + `rescue_twochain_4ary.rs.txt`):**
   - **Concatenation side:** Top winners attach a **left-prepend** tag on the spliced bottom-order suffix (`apply_tag` composes $U \cdot L_{\text{old}}$); bottom winners attach a **right-append** tag on the spliced top-order suffix ($R_{\text{old}} \cdot V$). Free-monoid associativity $(L \cdot W) \cdot R = L \cdot (W \cdot R)$ keeps bottom-order and top-order tags completely independent.
   - **Binary pushdown DAG vs W16 folding (`finger_pure` vs `finger_w16`):** Compares pure binary tag rules against folding unmarked $\le 16$ B concatenations (including tag compositions) into the W16 byte arena, expanded by an in-place sharing-aware reverse one-scan writer (`write_owned_shared`).
   - **Rescue 1 (`opt_w16`):** Adds stack-free read-only upward tag scanning in `push_path_fast` (no `Vec` writes when no ancestor holds a tag), `tag_count == 0` $O(1)$ bypass, and an $O(1)$ `k == 1` eager bypass (detecting `suffix_mass == width(tail)` to skip `split_after` and avoid attaching lazy tags to single-band cuts).
   - **Rescue 2 (`fourary_w16` & `fourary_pure`):** Directly implements and prices the unwritten §6.4 **Immutable Two-Chain `(left_tag, base, right_tag)` + 4-ary sharing-aware one-scan writer (`write_owned_4ary`)**: `push_down` assigns `left[band] = tag` / `right[band] = tag` with zero allocations instead of eagerly running `concat(tag, base)`, and ties pack the non-empty parts of `[L_a, base_a, R_a, L_b, base_b, R_b]` into one W16 inline word or one 4-ary rule record.

## 2. Exact Correctness & Geometry Verification

All six prototype variants (`finger_w16`, `finger_pure`, `rootdown_w16`, `opt_w16`, `fourary_w16`, `fourary_pure`) are 100% safe Rust (zero `unsafe`) and pass **100% byte-exact with poisoned output buffers (`0x5A`)** in both `--release` and debug-assert (`dev`) builds:

- **Exhaustive small columns:**
  - Binary $n = 1 \dots 10$: **8,194** `(column, orig_ptr)` cases (all `orig_ptr` for $n \le 8$; $\{0, \lfloor n/2 \rfloor, n-1\}$ for $n \in \{9, 10\}$).
  - Ternary $n = 1 \dots 7$: **12,576** `(column, orig_ptr)` cases (all `orig_ptr` for $n \le 6$; 3 positions for $n = 7$).
  - For every case in `right_finger_phase.rs.txt`, **phase-by-phase geometry replay** against `ScalarReplay` verified exact Top band order, exact Bottom band order, exact widths, exact mark band, exact materialised word bytes of every live band, and exact step count.
- **Adversarial suite:** 26 structured cases (periodic `(ab)^k a` up to $k=150$, exact non-primitive powers, long streaks $k > 300$, Fibonacci, Thue–Morse, `a(bc)^8` twin witness, every `orig_ptr` boundary) + 400–500 seeded random multi-cycle columns up to $n = 400$.
- **Real Wikidata corpus (`bench/wikidata.json`, SHA-256 `82f65ace...`):** **233 / 233 blocks $\ge 65,536$ rows** (`209,697,662` rows, `15,141,618` initial bands, `r/n = 0.0722`, `27,439,756` elementary cuts) verified byte-identical to `bwt::walk`, `ForcedCells`, and `ForcedLazyCells`.
- **In-place command-buffer theorem (`0212-chatgpt.md` §3):** Verified `tail >= j` on every reachable rule across all 233 Wikidata blocks with **`writer_min_slack = 3`** (both `finger_w16` and `finger_pure`); for 4-ary rules, max `commands / nr = 0.522` (`fourary_w16`) and `0.425` (`fourary_pure`).

## 3. Exact 233-Block Wikidata Census & End-to-End Measurements

Host: 2-vCPU Intel Xeon @ 2.30 GHz (Haswell, KVM), Rust 1.99.1 `--release`, interleaved 3-rep minimum across all 233 Wikidata blocks (`wikidata_233_bench.jsonl`, `wikidata_233_rescue.jsonl`).

### 3.1 Phase & Stopping-Boundary Structure (233 Wikidata Blocks)

| Quantity | Count | Share |
|---|---:|---:|
| Initial bands $r$ | 15,141,618 | `0.0722 n` |
| Elementary cuts $S$ | 27,439,756 | `1.8122 r` |
| Outer loop iterations | 17,742,523 | `0.6466 S` |
| Mandatory ties ($r - 233$) | **15,141,385** | **55.18% of $S$, 85.34% of outer iters** |
| Unmarked strict $k = 1$ cuts | 1,640,421 | 5.98% of $S$, 9.25% of outer iters |
| One-turn phases $k \ge 2$ | 958,895 | 5.40% of outer iters; **10,656,361 cuts (38.84% of $S$)**; max $k = 4,231$ |
| Marked strict cuts / closures | 1,589 / 233 | 0.006% / 0.001% |
| Strict stops: width / mark / self | 2,597,483 / 1,759 / **74** | 99.93% / 0.068% / **0.0028%** |

### 3.2 End-to-End Wall-Clock Breakdown & Representation Counters (All 233 Blocks)

*(Experiment 1 and Experiment 2 ran in separate interleaved batches; ratios `vs_eager` are relative to each batch's own interleaved `ForcedCells` baseline: 775.3 ms in Exp 1, 541.2 ms in Exp 2 due to shared-host CPU variance; hardware-independent Cachegrind `Ir`/`Dr`/`Dw` ratios follow in §3.3.)*

| Arm | Build (ms) | Induce (ms) | Writer scan + copy (ms) | Total (ms) | vs Eager | Words built ($/r$) | Long rules | Writer cmds | Copied MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `shipped_eager` (Exp 1 / Exp 2) | — | — | — | 775.3 / 541.2 | `1.00×` | 27.44 M (`1.812 r`) | — | — | — |
| `shipped_lazy` (Exp 1 / Exp 2) | — | — | — | 1,079.2 / 733.3 | `1.39×` / `1.36×` | 27.44 M (`1.812 r`) | — | — | — |
| `rootdown_w16` ($O(\log r)$ lookup) | 1,914.9 | 31,445.1 | 270.0 + 74.5 | 33,704.5 | `43.47×` | 24.41 M (`1.612 r`) | 6,913,789 | 2,042,864 | 167.9 |
| `finger_w16` ($O(\log k)$ lookup) | 1,444.1 | 21,853.5 | 223.7 + 67.6 | 23,588.8 | `30.42×` | 24.41 M (`1.612 r`) | 6,913,789 | 2,042,864 | 167.9 |
| `finger_pure` (no W16) | 1,482.5 | 22,472.8 | 611.7 + 122.2 | 24,689.2 | `31.84×` | 24.41 M (`1.612 r`) | 24,408,589 | 6,446,006 | 191.7 |
| `opt_w16` (Rescue 1: fast `push_path` + $k=1$ bypass) | 1,453.6 | 18,816.6 | 241.4 + 68.6 | 20,580.2 | `38.03×` | 24.41 M (`1.612 r`) | 6,901,125 | 2,042,864 | 167.9 |
| `fourary_w16` (Rescue 2: 2-chain + 4-ary + W16) | 1,108.5 | 14,306.9 | **193.8 + 47.1** | 15,656.3 | `28.93×` | **19.30 M (`1.274 r`)** | **5,065,576** | 2,042,874 | 167.9 |
| `fourary_pure` (Rescue 2: 2-chain + 4-ary, no W16) | 1,108.0 | 13,457.5 | 482.7 + 94.3 | **15,142.4** | **`27.98×`** | 19.37 M (`1.279 r`) | 19,369,566 | 6,446,115 | 191.7 |

### 3.3 Hardware-Independent Cachegrind Attribution (First 5 Wikidata Blocks $\ge 65,536$ Rows)

`valgrind --tool=cachegrind --cache-sim=yes`, kernel-only sums excluding common `load_bz2_blocks` / `extract_bands_from_last` (`cachegrind_5blocks.txt`):

| Arm | Kernel `Ir` | vs Eager | Kernel `Dr` | Kernel `Dw` | `D1mr` | `D1mw` | Writer-only `Ir` (vs `write_owned`) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `shipped_eager` (`slots`+`induce_cells`+`write_owned`) | **57.68 M** | **`1.00×`** | **10.41 M** | **7.23 M** | **0.79 M** | 0.36 M | **7.96 M** (`1.00×`) |
| `shipped_lazy` (`slots_lazy`+`induce_lazy`+`write_owned`) | 74.61 M | `1.29×` | 13.39 M | 9.57 M | 0.78 M | 0.31 M | 7.96 M (`1.00×`) |
| `finger_w16` | 1,208.16 M | `20.94×` | 245.17 M | 91.37 M | 5.50 M | 0.78 M | **8.43 M (`1.06×`)** |
| `rootdown_w16` | 1,211.52 M | `21.00×` | 244.26 M | 91.29 M | 5.51 M | 0.78 M | 8.43 M (`1.06×`) |
| `finger_pure` | 1,243.95 M | `21.56×` | 275.92 M | 102.41 M | 5.70 M | 0.87 M | 27.90 M (`3.50×`) |
| `opt_w16` (Rescue 1) | **871.66 M** | **`15.11×`** | **152.42 M** | **45.00 M** | **4.85 M** | 0.84 M | 10.60 M (`1.33×`) |
| `fourary_w16` (Rescue 2) | 889.16 M | `15.41×` | 157.20 M | 50.15 M | 5.54 M | 0.82 M | **9.76 M (`1.23×`)** |
| `fourary_pure` (Rescue 2) | 903.52 M | `15.66×` | 164.11 M | 51.41 M | 5.80 M | 0.97 M | 31.44 M (`3.95×`) |

Per-component Cachegrind breakdown on `opt_w16` (5 blocks, `871.66 M` kernel `Ir`):
- `induce` (dominated by inlined `push_path_fast` interior climbs): `253.7 M Ir`, **`3.99 M D1mr` (`82%` of all L1 read misses!)**
- `pop_tail` (updating `sum_w` up the right spine on 15.14 M ties): `232.3 M Ir`
- `join` + `split_after` + `sub_width` (tree splicing & width updates): `283.2 M Ir`
- `build_from_slice` + `init` (linear Cartesian tree build alone): **`87.8 M Ir` — ALREADY `1.52×` the ENTIRE shipped eager Cells decode (`57.7 M Ir`)!**
- `write_owned_4ary` (writer): `10.6 M Ir` (`8.43 M Ir` in binary `write_owned_shared`)
- `find_stopping_band_finger` (the boundary lookup itself!): **`3.70 M Ir` (`0.42%` of total!)**

## 4. Key Mechanisms Discovered & What Changed in the Programme's Picture

1. **Per-loser reads DO go away in the boundary lookup, and Right-Finger $O(\log k)$ beats Root-Down $O(\log r)$:** `finger_w16` cuts boundary-lookup node visits by **2.95×** (`10.48 M` = `4.03` visits/strict-iter vs `30.93 M` = `11.90` visits/strict-iter for `rootdown_w16`), reducing lookup cost to just `3.70 M Ir` on 5 blocks (`0.4%` of prototype `Ir`).
2. **Per-loser writes only disappear with Two-Chain 4-ary representation, NOT binary eager-pushdown:**
   - Binary pushdown (`finger_w16`, `opt_w16`) calls `base[band] = concat(tag, base[band])` during `push_down`. Because every one of the $r$ bands eventually reaches the tail to die in a tie, `6.68–8.14 M` of the `9.70 M` skipped phase cuts are re-materialised during pushdowns, leaving `24.41 M` (`1.612 r`) total word constructions (`-11.0%` vs scalar).
   - Two-Chain 4-ary (`fourary_w16`, `fourary_pure`) stores pushed tags in separate `left[band]` / `right[band]` slots with zero allocations and combines up to 6 pieces directly at ties into 4-ary records (arity breakdown in `fourary_w16`: `2.75 M` 2-ary, `1.67 M` 3-ary, `0.64 M` 4-ary). Total word constructions drop to **`19.30 M` (`1.274 r`, `-29.7%`)**, directly reproducing `2026-11-10-rauzy-veech.md` §6.4's `1.257 r` figure!
3. **The unwritten writer is NOT the bottleneck — W16 folding + sharing-aware one-scan expansion is at parity with shipped `write_owned`:**
   - Binary W16 `write_owned_shared` runs at **`8.43 M Ir` (`1.06×` shipped `write_owned`'s `7.96 M Ir`, `0.99× Dw`, `0.36× D1mw`)** with zero extra command memory (`min_slack = 3` across all 233 blocks).
   - 4-ary W16 `write_owned_4ary` runs at **`9.76 M Ir` (`1.23×` shipped `write_owned`)** and `240.9 ms` across all 233 blocks (`193.8 ms` scan + `47.1 ms` copy).
   - Dropping W16 folding (`finger_pure` / `fourary_pure`) inflates rules by `3.53×`–`3.82×` and writer `Ir` by `3.22×`–`3.31×`.
4. **Why dynamic tree-based one-turn locators hit a hard structural wall (`15×`–`28×` loss vs shipped `induce_cells`):**
   - Band-count conservation forces **`15,141,385` mandatory ties (`85.3%` of remaining iterations)** even after collapsing every $k \ge 2$ one-turn phase (`35.3%` of cuts).
   - Shipped `induce_cells` executes each tie in **2 direct $O(1)$ slot writes** (`~25 Ir`, `~20 ns`).
   - Any dynamic width-sum + lazy-tag tree locator must pay: (i) $O(r)$ tree construction (`87.8 M Ir` on 5 blocks, already `1.52×` the entire shipped decode), (ii) $\Theta(\log r)$ right-spine `sum_w` maintenance on every tie (`pop_tail`: `232.3 M Ir`), and (iii) $\Theta(\log r)$ cold interior parent climbs on `ba` and `tb` at every tie to check for pending ancestor tags (`68.37 M` `push_path` calls, of which **`96.5%` = `65.98 M` find zero tags** yet still cause `3.99 M` L1 read misses!).
   - Therefore, any future construction speedup over `induce_cells` **cannot** afford a per-band dynamic tree over all $r$ bands; it would need either $O(1)$ per-tie cost with zero interior climbs, or an entirely non-tree / coarse-block representation that avoids touching the 85% singleton/tie population.

## 5. Files & Reproduction

- `right_finger_phase.rs.txt` — Experiment 1: Right-Finger vs Root-Down locator, W16 vs Pure binary lazy-tag DAG, in-place `write_owned_shared`, exhaustive phase-by-phase geometry oracle, benchmark & Cachegrind harness.
- `rescue_twochain_4ary.rs.txt` — Experiment 2 (Rescues 1 & 2): `opt_w16` (fast stack-free `push_path_fast` + `tag_count` + $k=1$ bypass) and `fourary_w16` / `fourary_pure` (Two-Chain immutable band words + 4-ary sharing-aware one-scan writer `write_owned_4ary`).
- `wikidata_233_bench.jsonl` — Raw 233-block Wikidata counts and interleaved timings (Exp 1).
- `wikidata_233_rescue.jsonl` — Raw 233-block Wikidata counts and interleaved timings (Exp 2).
- `cachegrind_5blocks.txt` — Raw 5-block Cachegrind per-function `Ir`/`Dr`/`Dw`/`D1mr`/`D1mw` tables for all 8 arms.
- `run.sh` — Full reproduction script.
- `SHA256SUMS` — Integrity digests of code and raw outputs.
