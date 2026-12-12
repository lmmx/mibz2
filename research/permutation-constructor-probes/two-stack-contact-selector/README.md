# Two-stack decoder: contact-ownership root selection on the split overlap graph

**Claim**: `permutation-constructor-golf--two-stack-contact-selector`
**Mechanism**: `two-stack-split-overlap-tree-contact-selector`
**Draws on**:
- `326bdb12618d252330d3ecc4d7080ab5060f3c8b:research/foundations/two-stacks/README.md` (byte-exact two-stack reference)
- `c9db372ceeb9cd22243159718700b5cec4397d7a:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0721-independent-positive.md` (variable F/B contact directions beyond suffix rule)

## 1. Frozen Question & Prior-Attempt Check

**Question**: Starting from the byte-exact two-stack reference (`326bdb12618d`, `research/foundations/two-stacks/`), can choosing forward/backward contact ownership on tree components of the split overlap graph via a linear-time subtree-sum root selector (and an exact intra-component caterpillar prefix-sum variant, falling back to the right-end selector wherever unsupported or non-improving; keeping the unchanged `Reader<8>` writer) reduce **total paid construction + writer cost** after paying for selection, generalized non-suffix pairing, and fallbacks?

**Closest prior attempts**:
1. **Two weighted stacks (`326bdb12618d`, `research/foundations/two-stacks/README.md`)**: Uses a fixed right-end contact selector (`a <= c` assigns contact to F, else B), guaranteeing every assigned contact is a suffix of its wire and allowing single-ended stacks and nonnegative right-end distance shifts on cycles. On Wikidata 233 large blocks: threshold 0 gives 28.83M contacts, 8.20M rules, 37.33M packed writes; threshold 16 cuts contacts to 2.61M and rules to 1.05M, but *increases* packed writes to 56.44M (proving contact count alone is not a valid proxy for total cost).
2. **Chord projection (`4ff5eb3b9`, `research/synthesis/chords/README.md`)** and **switch elimination (`docs/journal/2026-11-18-astra-investigation-3.md`)**: Uses undirected forests / pseudoforests on run-overlap graphs; explicit linear selection cost 37.38B instructions on 233 large blocks.
3. **Positive reweighting & variable two-stack directions (`c9db372ce`, `research/synthesis/gauge/README.md`, `2026-12-12-0721-independent-positive.md`)**: Observes that two-stack contact directions need not be suffixes (at most one F per incoming wire and one B per outgoing wire), posing the open question of optimizing turn/origin weight in linear time.

**What changes here**: On each tree component $C$ of the split overlap graph at a vertex (a caterpillar with $|E(C)| = |V(C)| - 1$), choosing the single unassigned vertex $r \in V(C)$ uniquely fixes contact ownership for all edges in $C$. Because non-suffix contacts allow an internal wire $i$'s incoming B-interval $I_B(i)$ and outgoing F-interval $I_F(i)$ to be disjoint or partially overlapping (so origin width $s_i = |I_B(i) \cap I_F(i)| \le \min(b_i, f_i)$ can drop sharply, even to $0$), picking better roots can shrink the origin mass $T = \sum_i s_i$ passed to the next round. We implement the exact linear-time generalized two-stack engine (two-ended deque per node, $O(1)$ intrusive split-list birth ordering, and signed-shift cycle feedback division) and test whether root selection pays for itself end-to-end against both the unchanged right-end reference and shipped Open.

## 2. Frozen Contract, Variants & Decision Rule (Pre-Data)

- **Writer untouched**: `research/foundations/two-stacks/stack_read.hpp` (`stacks::Reader<8>`) is included verbatim without modification. Our constructor emits the exact same `stacks::Book` and `std::vector<stacks::Report>` interface.
- **Correctness gates**:
  1. **Exhaustive & adversarial wirings**: All 94,119 test cases from `research/foundations/two-stacks/verify.cpp` (permutations $n \le 7$, random graphs up to 45 wires, variable vertex cuts, transposes, splits, external port cuts, and 900,000-slot feedback cycles) must pass under `-fsanitize=address,undefined -fno-sanitize-recover=all`, verifying exact output pairings, maximal equal-itinerary intervals, ordered pairing, cycles, primary cut, and exact spelling via `Book::expand`, `Reader<1>`, `Reader<3>`, and `Reader<8>`.
  2. **Pinned Wikidata slice**: Window `w00` of pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), blocks `0..36` (37 blocks, 19,800,013 decoded bytes; 22 large 900 kB blocks + 15 small blocks). Every block must match dense `oracle` pre-RLE1 bytes and `bzip2 -dc` decoded bytes + block CRC32.
  3. **Full pinned Wikidata (431 blocks, 209,700,196 decoded bytes)**: Required if any variant passes the slice screen, plus matched end-to-end comparison against both unchanged `ref_right_end` and shipped `mibz2` Open (full setup, fallback, delivery, CRC).
- **Primary screen arms** (compiled with identical `g++ -std=c++20 -O3`, single-core pinned, paired warm repeats):
  1. `ref_right_end`: Unchanged `stacks::Solver` from `326bdb12618d` (single-ended stack, right-end selector).
  2. `gen_right_end`: Identical right-end contacts run through the generalized non-suffix engine (isolates generalized-engine overhead from root selection).
  3. `subtree_fixed`: One-pass subtree-sum root selector on split-overlap tree components with other-side choices fixed (initialized from right-end), falling back to right-end on any component where true evaluated origin width does not strictly improve (fallback charged).
  4. `caterpillar_exact`: Exact $O(|C|)$ intra-component caterpillar prefix-sum root selector accounting for wires whose $i^-$ and $i^+$ lie in the same component $C$, falling back to right-end whenever $T(r^*) \ge T(r_0)$ (fallback charged).
  - Additional diagnostic arms (e.g., Gauss-Seidel vs Jacobi fixed-other, round-selective application, `t in {0, 1, 4, 8, 16}`, or origin-count/hybrid scoring) may be logged within this bounded investigation to dissect causes.
- **Paid metrics**: selector time, construction time (total `Solver`), writer prep + evaluation time (`Reader<8>` + reverse + RLE1), total paid time, contacts, wire states, legs, rules, rounds, origin mass $T$, origins $q$, components flipped vs fallen back, peak scratch bytes, and writer counters (`writes`, `steps`, `calls`).
- **Pre-data decision rule**:
  - Never promote on contact count, origin mass, or rule count alone.
  - **PROMOTE TO FULL-CORPUS & OPEN COMPARISON**: Only if a candidate selector beats `ref_right_end` by $\ge 3\%$ on paired median **total paid construction + writer time** on the 37-block slice with zero correctness errors and bounded scratch bytes.
  - **PROMOTE TO i9 QUEUE HANDOFF**: Only if it also wins the matched fully paid end-to-end comparison against unchanged prototype and Open across all 431 blocks (no workstation execution in this session).
  - **SCOPED STOP**: Otherwise record the exact causal breakdown (selector cost, generalized-engine cost, structural change, writer-cost impact) and interface findings.
- **Finite budget**: Single bounded session ($\le 4$ h lease), local 2-vCPU VM only, zero workstation spend.

## 3. Append-Only Experiment Log

### Verdict: SCOPED STOP (do not promote to full-corpus Open match or i9 queue)

Choosing forward/backward contact ownership via one-pass subtree-sum (Jacobi or Gauss-Seidel) or exact $O(|C|)$ intra-component caterpillar prefix-sum root selection on tree components of the split overlap graph **fails to pay for itself on every threshold $t \in \{0, 1, 4, 8, 16\}$** on the pinned Wikidata `w00` slice (37 blocks, 19,800,013 decoded bytes; 22 large 900 kB + 15 small blocks), even after a streaming register-only L1-resident selector and fast-path single-ended stack rescue (`lean_stacks.hpp`).

Although root selection cuts total origin mass $T$ by **-41.6% to -47.4%**, reduces max rounds by 1 (`6 -> 5` at $t=0$; `5 -> 4` at $t=16$), and cuts grammar rules by **-19.2% to -19.9%**, it:
1. **Slows construction (`const_ms`) on every threshold**: `1.34x–1.53x` slower than unchanged `ref_right_end` (and `1.05x–1.14x` slower even than `lean_fast_ctrl`, because the streaming selector alone costs **2x–5x more time than it saves in downstream construction**);
2. **Slows total paid decode (`total_ms`) on every threshold**: `1.204x` at $t=0$, `1.087x` at $t=1$, `1.051x` at $t=4$, `1.054x` at $t=8$, `1.007x` at $t=16$ vs `ref_right_end` (failing the pre-data $\ge 3\%$ win gate on every threshold; for scale, single-threaded shipped `mibz2` Open takes **135.95 ms** end-to-end including Huffman scan on the same `w00.bz2` slice vs `ref_right_end` 817–1999 ms excluding Huffman);
3. **Increases unchanged `Reader<8>` packed write work** by **+1.3% to +1.6%** (`writes`) and **+0.5% to +1.3%** (`steps`) across every threshold;
4. **Increases peak construction scratch memory by 6.5x–9.5x** (`1.91 MB -> 13.15–18.88 MB` at $t=0$; `0.33 MB -> 2.44–3.25 MB` at $t=16$).

Per the frozen decision rule, this investigation stops at the slice screen with no workstation run or i9 queue handoff.

---

### Environment & Pins
- Base commit: `c9db372ceeb9cd22243159718700b5cec4397d7a` (two-stack reference `326bdb12618d252330d3ecc4d7080ab5060f3c8b` untouched).
- Host: 2-vCPU Intel Xeon @ 2.30 GHz (AVX2/BMI2, Linux x86-64), pinned to CPU 0 via `taskset -c 0`.
- Compiler: `g++` (Ubuntu 13.3) `-std=c++20 -O3 -Wall -Wextra -Werror` with assertions enabled (matching `research/foundations/two-stacks/README.md`); Rust `1.99.1` for observation extraction and `mibz2` Open reference.
- Corpus: Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 decoded bytes); screen slice = window `w00` = first 37 blocks (`0..36`, 968,019 compressed bytes, 19,800,013 decoded bytes, 19,800,435 pre-RLE1 bytes; 22 blocks $>500\text{k}$ + 15 small blocks).

---

### Exactness Verification Results
1. **Exhaustive & adversarial wiring verification (`test_verify.cpp`, ASan + UBSan `-O1 -g -fsanitize=address,undefined -fno-sanitize-recover=all`)**:
   - All 7 selector modes (`RightEnd`, `LeftEnd`, `SubtreeFixedJacobi`, `SubtreeFixedGS`, `CaterpillarExact`, `CaterpillarCount`, `RandomStress`) passed **18,519 cases each (129,633 total checks)** covering all permutations $n \le 6$ with variable vertex cuts/transposes/splits/port-cuts, 1,800 random systems up to 45 wires, and 900,000-slot feedback cycles (up to 899,998 laps), verifying exact output pairings, maximal equal-itinerary intervals, ordered pairing, cycles, primary cut, exact `CaterpillarExact` score assertions, and exact spelling via `Book::expand`, `Reader<1>`, `Reader<3>`, and `Reader<8>`.
2. **Lean hybrid fast/slow engine fuzz check (`lean_stacks.hpp`, ASan + UBSan)**:
   - Passed 2,000 random graphs $\times$ 4 modes (`FastPathControl`, `SubtreeGS`, `SubtreeGSNonTriv`, `SubtreeGSR0Only`) = 8,000 checks with exact `fw == f.a[i].w && bw == b.a[i].w` assertions.
3. **Wikidata `w00` exactness**:
   - Every arm across $t \in \{0, 1, 4, 8, 16\}$ matched dense `oracle(b.last(), b.p)` pre-RLE1 bytes and per-block bzip2 CRC-32 on **37/37 blocks**.
   - `subtree_gs` ($t=0$) decoded output stream matched `bzip2 -dc w00.bz2` byte-for-byte (`cmp` exit 0, 19,800,013 bytes).

---

### Stage 1 Screen: Full Generalized Engine (`bench_screen.cpp`, `gen_stacks.hpp`)

Pinned CPU 0, 3 interleaved warm repeats after 1 warmup (`results/screen_w00_t0.tsv`, `results/screen_w00_t16.tsv`):

**Threshold 0 (primary-only cut, 37 blocks, 19.8 MB):**

| Arm | `source_ms` | `sel_ms` | `const_ms` | `prep_ms` | `eval_ms` | `total_ms` | `max_lvl` | `wires` | `contacts` | `legs` | `rules` | `origin_mass` | `origins` | `flipped` | `fallback` | `writes` | `scratch_kb` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ref_right_end` | 83.90 | 0.00 | **693.74** | 427.52 | 439.03 | **1648.59** | 6 | 1,868,342 | 2,323,490 | 919,616 | 687,127 | 4,583,438 | 455,237 | 0 | 0 | **3,521,221** | **1,908** |
| `gen_right_end` | 87.64 | 88.64 | 1054.21 | 444.14 | 455.71 | 2038.73 | 6 | 1,868,342 | 2,323,490 | 925,898 | 687,127 | 4,583,438 | 455,237 | 0 | 0 | 3,521,221 | 15,590 |
| `left_end` | 88.08 | 186.36 | 1375.79 | 558.46 | 489.41 | 2522.49 | 7 | 2,036,076 | 2,525,320 | 1,162,935 | 854,839 | 6,364,326 | 563,143 | 1,546,496 | 0 | 3,572,117 | 18,713 |
| `subtree_jacobi` | 91.83 | 190.59 | 1077.82 | 415.00 | 436.96 | 2016.22 | 5 | 1,737,618 | 2,133,666 | 771,285 | 556,405 | 2,734,492 | 380,230 | 31,521 | 1,309,773 | 3,578,316 | 18,373 |
| `subtree_gs` | 101.20 | 203.85 | 1078.90 | 415.48 | 429.31 | 2017.11 | 5 | 1,731,918 | 2,127,392 | 764,873 | 550,706 | 2,676,758 | 377,747 | 33,780 | 1,302,388 | 3,572,616 | 17,361 |
| `caterpillar_exact` | 92.93 | 413.96 | 1324.90 | 421.49 | 427.69 | 2277.33 | 5 | 1,732,964 | 2,128,899 | 765,878 | 551,752 | 2,688,774 | 378,211 | 33,711 | 1,303,042 | 3,580,226 | 18,879 |
| `caterpillar_count` | 94.35 | 406.75 | 1318.47 | 416.07 | 427.85 | 2241.26 | 5 | 1,736,951 | 2,134,836 | 769,750 | 555,739 | 2,751,622 | 379,639 | 33,461 | 1,305,329 | 3,565,209 | 18,879 |

**Threshold 16 (Open maximal intervals, 37 blocks, 19.8 MB):**

| Arm | `source_ms` | `sel_ms` | `const_ms` | `prep_ms` | `eval_ms` | `total_ms` | `max_lvl` | `wires` | `contacts` | `legs` | `rules` | `origin_mass` | `origins` | `flipped` | `fallback` | `writes` | `scratch_kb` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ref_right_end` | 151.07 | 0.00 | **111.54** | 50.31 | 638.61 | **956.17** | 5 | 262,753 | 257,263 | 254,453 | 102,253 | 4,017,028 | 40,347 | 0 | 0 | **5,082,673** | **334** |
| `gen_right_end` | 145.62 | 14.96 | 172.18 | 49.54 | 634.85 | 1000.67 | 5 | 262,753 | 257,263 | 255,203 | 102,253 | 4,017,028 | 40,347 | 0 | 0 | 5,082,673 | 2,737 |
| `subtree_jacobi` | 140.12 | 25.03 | 174.10 | 47.43 | 621.50 | 976.88 | 4 | 232,544 | 230,536 | 210,708 | 83,413 | 2,180,632 | 25,154 | 12,335 | 89,316 | 5,165,414 | 3,173 |
| `subtree_gs` | 155.59 | 18.38 | 163.74 | 51.24 | 637.94 | 1004.20 | 4 | 231,458 | 229,702 | 209,000 | 82,628 | 2,113,001 | 24,513 | 12,945 | 88,028 | 5,157,547 | 3,018 |
| `caterpillar_exact` | 143.50 | 75.50 | 212.48 | 51.84 | 625.97 | 1035.91 | 4 | 231,880 | 230,142 | 209,566 | 83,061 | 2,159,116 | 24,780 | 12,682 | 88,552 | 5,178,379 | 3,251 |
| `subtree_r1plus` | 138.08 | 12.72 | 177.15 | 57.83 | 621.67 | 996.31 | 4 | 256,291 | 252,206 | 245,082 | 96,850 | 3,852,402 | 37,351 | 3,155 | 36,899 | 5,052,396 | 2,737 |

---

### Stage 2 Rescue: Streaming Register-Only Selector + Fast-Path Hybrid Engine (`bench_lean.cpp`, `lean_stacks.hpp`)

To test whether Stage 1 failed only because `gen_stacks.hpp` materialized `vector<Contact>` (~35 MB) and stored deque links inside 48-byte `GenLeg`s, we implemented `lean_stacks.hpp`:
- **Zero `vector<Contact>` allocation**: streams one component at a time into a tiny L1-resident `CompEdge` buffer using only two scalar registers (`delta_in`, `delta_out`) for the reverse-sweep subtree-sum pass (zero $O(n)$ `node_delta`/`parent_edge` arrays).
- **Fast-path single-ended stack**: dispatches every tree without flipped non-suffix contacts (95.9% of trees at $t=0$, 84.5% at $t=16$) to the exact `stacks.hpp` single-ended L1 stack; non-suffix trees use a separate per-tree L1-resident `DqNode` pool.
- Also tested skipping trivial 1-edge components (`lean_subtree_nt`) and Round-0-only selection with verbatim `stacks::Round` on rounds $\ge 1$ (`lean_subtree_r0`).

Pinned CPU 0, 5 interleaved warm repeats after 1 warmup (`results/lean_w00_t{0,1,4,8,16}.tsv`):

| $t$ | Arm | `sel_ms` | `const_ms` | `prep_ms` | `eval_ms` | `total_ms` | `const` vs `ref` | `total` vs `ref` | `origin_mass` | `wires` | `rules` | `writes` | `scratch_kb` |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **0** | `ref_right_end` | 0.00 | **933.20** | 447.27 | 467.36 | **1999.02** | 1.000x | 1.000x | 4,583,438 | 1,868,342 | 687,127 | **3,521,221** | **1,908** |
| 0 | `lean_fast_ctrl` | 132.64 | 1291.23 | 494.78 | 459.38 | 2346.96 | 1.384x | 1.174x | 4,583,438 | 1,868,342 | 687,127 | 3,521,221 | 11,608 |
| 0 | `lean_subtree_gs` | 328.45 | 1423.40 | 429.36 | 465.69 | 2407.68 | 1.525x | 1.204x | 2,676,758 (-41.6%) | 1,731,918 (-7.3%) | 550,706 (-19.9%) | 3,572,616 (+1.5%) | 13,146 |
| 0 | `lean_subtree_nt` | 318.37 | 1402.49 | 443.72 | 453.48 | 2393.59 | 1.503x | 1.197x | 2,679,126 (-41.5%) | 1,735,517 (-7.1%) | 554,301 (-19.3%) | 3,565,459 (+1.3%) | 13,146 |
| 0 | `lean_subtree_r0` | 261.97 | 1363.44 | 464.10 | 470.91 | 2416.67 | 1.461x | 1.209x | 2,792,955 (-39.1%) | 1,762,520 (-5.7%) | 581,308 (-15.4%) | 3,580,469 (+1.7%) | 13,146 |
| **1** | `ref_right_end` | 0.00 | **660.77** | 266.34 | 547.35 | **1608.91** | 1.000x | 1.000x | 4,415,153 | 1,179,764 | 506,765 | **4,079,862** | **1,192** |
| 1 | `lean_fast_ctrl` | 65.62 | 844.08 | 254.45 | 535.44 | 1766.44 | 1.277x | 1.098x | 4,415,153 | 1,179,764 | 506,765 | 4,079,862 | 8,770 |
| 1 | `lean_subtree_gs` | 151.40 | 889.37 | 236.66 | 499.38 | 1748.12 | 1.346x | 1.087x | 2,475,384 (-43.9%) | 1,035,346 (-12.2%) | 407,599 (-19.6%) | 4,146,602 (+1.6%) | 9,728 |
| **4** | `ref_right_end` | 0.00 | **223.48** | 109.85 | 546.04 | **993.57** | 1.000x | 1.000x | 4,227,069 | 558,768 | 228,443 | **4,489,051** | **676** |
| 4 | `lean_fast_ctrl` | 27.87 | 262.32 | 113.83 | 539.00 | 1027.67 | 1.174x | 1.034x | 4,227,069 | 558,768 | 228,443 | 4,489,051 | 4,977 |
| 4 | `lean_subtree_gs` | 73.11 | 299.15 | 110.45 | 533.69 | 1043.91 | 1.339x | 1.051x | 2,313,172 (-45.3%) | 495,076 (-11.4%) | 184,614 (-19.2%) | 4,552,314 (+1.4%) | 5,524 |
| **8** | `ref_right_end` | 0.00 | **151.10** | 75.94 | 534.73 | **873.16** | 1.000x | 1.000x | 4,145,770 | 413,256 | 159,165 | **4,696,137** | **528** |
| 8 | `lean_fast_ctrl` | 11.96 | 183.20 | 84.16 | 530.88 | 905.95 | 1.212x | 1.038x | 4,145,770 | 413,256 | 159,165 | 4,696,137 | 3,428 |
| 8 | `lean_subtree_gs` | 38.82 | 205.74 | 76.66 | 525.92 | 920.38 | 1.362x | 1.054x | 2,232,882 (-46.1%) | 366,601 (-11.3%) | 128,486 (-19.3%) | 4,764,502 (+1.5%) | 3,484 |
| **16** | `ref_right_end` | 0.00 | **96.31** | 49.73 | 560.20 | **817.41** | 1.000x | 1.000x | 4,017,028 | 262,753 | 102,253 | **5,082,673** | **334** |
| 16 | `lean_fast_ctrl` | 8.14 | 115.63 | 49.60 | 542.22 | 816.53 | 1.201x | 0.999x | 4,017,028 | 262,753 | 102,253 | 5,082,673 | 2,204 |
| 16 | `lean_subtree_gs` | 29.75 | 129.53 | 43.24 | 538.99 | 822.86 | 1.345x | 1.007x | 2,113,001 (-47.4%) | 231,458 (-11.9%) | 82,628 (-19.2%) | 5,157,547 (+1.5%) | 2,440 |

**Reference context on same `w00.bz2` slice (pinned CPU 0, 1 thread):** shipped `mibz2` Open (`target/release/examples/bzcat 1`, full Huffman scan + MTF + Open BWT + RLE1 + CRC32 + delivery) = **135.95 ms** median (all 5 warm repeats: `135.92, 139.91, 135.95, 131.87, 140.03 ms`).

---

### Causal Dissection & Useful Interface Findings

1. **Why origin-mass reduction (-41.6%..-47.4%) fails to shrink paid construction**:
   - **Round-0 dominance & mass-vs-count gap** (`results/diag_w00_t0.tsv`): Round 0 accounts for **63.2% of wires** (1.18M / 1.87M), **62.4% of contacts** (1.45M / 2.32M), and **~73% of construction time**; its wires and contacts are completely invariant to contact selection. Cutting Round 0 origin mass $T_0$ by **-38.9%** (`3,936,477 -> 2,405,156`) mainly narrows wide origins without eliminating them, reducing Round 0 origin *count* $q_0$ by only **-6.5%** (`267,495 -> 250,215`) and Round 1 wires by only **-7.3%** (`402,845 -> 373,432`). Even explicitly minimizing origin count (`caterpillar_count`) lowers $q_0$ by only 431 more (`249,784`, -0.17%). The dramatic percentage reductions (`-24.6%` R2, `-61.4%` R3, `-98.1%` R4) occur in late rounds that already represent only ~12% of construction time.
   - **Random-access barrier of cross-component selection**: Even with zero `Contact` materialization and register-only (`delta_in`, `delta_out`) subtree sums, reading the fixed other-side intervals `cur_b[j]` and `cur_f[i]` during the second sweep indexes wire IDs in two different orders (X-order and Y-order = a random permutation across ~19 MB at $t=0$). That extra selector pass alone costs **+195.8 ms** (`t=0`), **+85.8 ms** (`t=1`), **+45.2 ms** (`t=4`), **+26.9 ms** (`t=8`), **+21.6 ms** (`t=16`) — which is **2x–5x larger than the entire downstream stream+`next()` time saved** (`-63.6 ms`, `-40.5 ms`, `-8.4 ms`, `-4.3 ms`, `-7.7 ms` respectively, comparing `lean_subtree_gs` vs `lean_fast_ctrl`).
   - **Split-overlap graph topology on real Wikidata**: In Round 0 ($t=0$), **80.6%** of components (`736,050 / 913,693`) are trivial 1-edge exact matches; the 177,643 nontrivial caterpillar components average only **4.01 contacts** each, and only **33,780** components (2.5% of all, 15.3% of nontrivial) actually flip. Because components are tiny, intra-component coupling (`i-` and `i+` in the same component) is negligible: `caterpillar_exact` saves no more mass than `subtree_gs` while costing ~2x more selector time.
   - **Writer work moves the wrong direction**: Every origin-reducing selector increases unchanged `Reader<8>` packed writes by **+1.3% to +1.6%** and inner steps by **+0.5% to +1.3%** across all five thresholds; the minor `Reader<8>` prep reduction from ~19–20% fewer rules never offsets the construction loss.

2. **Reusable mathematical & interface findings**:
   - **Non-suffix contact interface (`gen_stacks.hpp`)**: Any tree-component root choice produces a valid two-stack grammar consumed verbatim by `stacks::Reader<8>` (`326bdb12618d`), preserving maximal equal-itinerary intervals, ordered pairing, and primary cut. Every component of the split overlap graph at a vertex is a caterpillar separated by `a == c` boundaries; reversing the sweep order gives a parent-before-child tree traversal requiring only two scalar registers (`delta_in`, `delta_out`). Non-suffix contacts yield two-ended meeting pops ($m_L, m_R$), $O(1)$ birth-order preservation via an intrusive doubly-linked split list, and a unified signed-shift cycle feedback recurrence ($\Delta = U_L - A$, exact for $\Delta > 0$, $\Delta < 0$, $\Delta = 0$, $|\Delta| \ge U$, and $U = 0$).
   - **Design guidance for future two-stack work**: Any paid constructor speedup for two-stacks should preserve the **single-pass suffix invariant** (avoiding both a second X/Y random-lookup pass and non-suffix deque/cycle machinery) and target Round 0's single-pass memory footprint/layout or direct output evaluation (52% of total time at $t=0$, 75% at $t=16$).

---

### Reproducible Commands

```sh
# 1. Exhaustive + random + 900k-cycle ASan+UBSan verification (all 7 modes, 129,633 checks):
d=$(mktemp -d)
g++ -std=c++20 -O1 -g -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all \
    research/permutation-constructor-probes/two-stack-contact-selector/test_verify.cpp \
    -o "$d/test_verify"
"$d/test_verify"

# 2. Extract pinned Wikidata observations (wikidata.bz2 SHA-256: 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915):
mkdir -p "$d/obs/src"
cp research/foundations/connection-halving/entropy.rs "$d/obs/src/main.rs"
cat >"$d/obs/Cargo.toml" <<EOF
[package]
name = "observation"
version = "0.1.0"
edition = "2021"
[dependencies]
mibz2 = { path = "$(git rev-parse --show-toplevel)" }
EOF
cargo run --release --manifest-path "$d/obs/Cargo.toml" -- "$WIKI" >"$d/wikidata.obs"

# 3. Compile and run Stage 1 screen + per-round diagnostic (w00 = first 37 blocks):
g++ -std=c++20 -O3 -Wall -Wextra -Werror \
    research/permutation-constructor-probes/two-stack-contact-selector/bench_screen.cpp \
    -o "$d/bench_screen"
taskset -c 0 "$d/bench_screen" --obs "$d/wikidata.obs" --max-blocks 37 --threshold 0 --repeats 3 --verify-oracle
taskset -c 0 "$d/bench_screen" --obs "$d/wikidata.obs" --max-blocks 37 --threshold 0 --diag-rounds
taskset -c 0 "$d/bench_screen" --obs "$d/wikidata.obs" --max-blocks 37 --threshold 16 --repeats 3

# 4. Compile and run Stage 2 lean streaming rescue across thresholds 0, 1, 4, 8, 16:
g++ -std=c++20 -O3 -Wall -Wextra -Werror \
    research/permutation-constructor-probes/two-stack-contact-selector/bench_lean.cpp \
    -o "$d/bench_lean"
for T in 0 1 4 8 16; do
  taskset -c 0 "$d/bench_lean" --obs "$d/wikidata.obs" --max-blocks 37 --threshold "$T" --repeats 5 --verify-oracle
done

# 5. Matched 1-thread shipped mibz2 Open reference on w00.bz2 (first 968,019 bytes of wikidata.bz2):
cargo build --release --example bzcat
head -c 968019 "$WIKI" > "$d/w00.bz2"
taskset -c 0 target/release/examples/bzcat 1 < "$d/w00.bz2" > /dev/null
```

