# Whole-Span Reverse Emission and SCC-Condensed Zero-Replay Evaluation

- **Investigation:** `decoder-composition--whole-span-reverse-emission`
- **Mechanism:** `whole-span-reverse-donor-interval-emission`
- **Pins:**
  - `bc5cde4d11bc5ca1c0c96f478c6a59c38be27714`: bytewise reverse forest & Fibonacci replay obstruction (`research/composition-probes/exchange-seat-b/fibonacci-replay/check.cpp`)
  - `5f25620a9e72d8b19ec19b1b4b13856ed4cbb672`: extremal-rank placed copy-program constructor and controls (`demand.hpp`, `emit.hpp`)
  - `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`: pinned 431-block Wikidata corpus (`windows/wikidata-20261019`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `209,700,196` decoded bytes; 233 large blocks > 500,000 bytes cover `209,691,304` bytes)
  - Base `master`: `99bce787`
- **Verdict:** **Mixed (Obstruction + New Exact Operation + Economic Boundary for Synthesis)**
  1. **Direct whole-span reverse emission** (`ws-base`, `ws-merged-lit`, `ws-period`, `ws-coalesce-diag`) fails to eliminate per-byte dependency lookups on `5f25620a`'s placed copy-programs due to three structural obstructions (Root-Width, Literal-Gap Fragmentation, and Post-Wave-0 Coalescing Absence), plus an exact width-1 obstruction on the Fibonacci family.
  2. **On-the-Fly Forward Tarjan SCC-Condensed Whole-Span Reverse Emission (`scc-ws`)** escapes both Wikidata obstructions while preserving **strict zero-replay (`written == E`)** and exact byte/CRC output on all 11,807 synthetic inputs, Fibonacci `k = 8..27`, and all 431 Wikidata blocks: **320.9x fewer donor-index queries** (`404.25M -> 1.26M`), **791.3x fewer tree nodes** (`10.08B -> 12.74M`), **100% of per-byte backtracks eliminated** (`194.55M -> 0`), and **241x faster wall time** (`~139 s -> 576.2 ms`).
  3. **Budgeted Demand with `scc-ws` Fallback (`demand-budget-scc`)** directly resolves `bc5cde4d`'s open question: retains `demand-whole`'s speed on all 431 Wikidata blocks (`330.6 ms`, `0` triggers, `+2.02%` replay) while capping Fibonacci `k = 16..27` at `<= 2E` writes (`n - 3` writes after trigger at `peak_stack = 3` for `k >= 20`).
  4. **Economic boundary (No i9 dispatch):** Even emission-only (`316–576 ms`, excluding Huffman, MTF/RLE2, `6,017 ms` construction, RLE1, and CRC-32) already consumes **45–82%** of matched fully paid `mibz2` Open 1T end-to-end (`706.6 ms` on the same pinned VM core). Optimizing a placed-program evaluator in isolation cannot beat Open; the synthesis lane needs a representation with far fewer commands/literals or cache-resident/streaming emission rather than another `Program` evaluator.

---

## 1. Structural Obstructions for Direct Whole-Span Reverse Emission

Let a placed copy-program `(n, literals, commands)` have `R` pairwise-disjoint destination commands `C_i = [lo_i, hi_i)` with nonzero displacement `dx_i` and donor `S_i = [lo_i + dx_i, hi_i + dx_i) subset [0, n)`, covering `E = sum_i (hi_i - lo_i)` non-literal bytes (`194,550,320` across 431 Wikidata blocks; `R = 3,344,746`, mean command width **`58.17 B`**). Because extremal rank descent guarantees the byte dependency graph `parent(x) = x + dx_i` is a forest rooted at `literals`:

- **Theorem 1 (Zero-Replay Non-Overlapping Propagation):** Lifting reverse DFS from bytes to maximal ready spans `[a, b)` via `I = [a, b) cap S_i -> D = I - dx_i` covers every non-literal byte **exactly once** (`written == E`, zero replay) with strictly disjoint `D cap I = emptyset` (`memcpy`, never `memmove`), and forces `|I| <= |dx_i|` on every hit. When `|I| == |dx_i|` inside a self-overlapping command (`|dx_i| < hi_i - lo_i`), exact periodic closure fills `[lo_i, p)` (`dx_i > 0`) or `[q, hi_i)` (`dx_i < 0`) in one tight fill and pushes one merged span tagged `skip_cmd = i`.
- **Obstruction 1 (Root-Width Obstruction on `bc5cde4d` literals):** Direct reverse propagation cannot widen a span (`|D| = |I| <= |[a, b)|`). In `5f25620a`'s `build_program`, each of the `15,145,485` BWT run heads emits a separate literal record (mean width `1.00029 B`), even though `11,800,739` items have `width == 0` and sit adjacent to the preceding literal. Consequently, `ws-base` on unmerged literals emits **`194,550,320` width-1 spans and `0` spans of width `>= 2`** (100.0000% bytewise).
- **Obstruction 2 (Literal-Gap Fragmentation):** Merging the `15.15M` adjacent raw literals into the `3,337,238` maximal contiguous literal gaps between commands (`ws-merged-lit`, mean gap `4.54 B`) still shatters the `3.34M` wide commands (mean `58.17 B`) into **`111,063,378` tiny spans** (mean width **`1.75 B`**, `114.40M` queries, `1.76B` tree nodes), because eager reverse propagation fires a narrow slice of every covering command the instant each narrow literal gap arrives. Only `54` of `3,344,746` commands (`0.0016%`) are self-overlapping, so periodic closure fires only `20` times (`28` steps saved).
- **Obstruction 3 (Adjacency Coalescing Does Not Rescue Eager Reverse Emission):** Wave-level BFS sorted adjacency coalescing (`ws-coalesce-diag`) finds `11,811,217` merges total, of which `~11,800,739` are simply initial wave-0 literal merges; across all `37,696` subsequent waves combined, only **`~10,478` merges** occur (`0.01%` of `111.06M` spans; mean width stays `1.75 B`, `0` spans of width `>= 256`). Even a global all-waves `Ready` bitmap (`wave-bitmap`) reaches only `2.83 B` mean piece width (`68.65M` pieces). Adjacent bytes in a command's donor arrive at **different forest depths**, so ready-span coalescing cannot recover whole-command width.
- **Obstruction 4 (Fibonacci Family `k = 8..24`):** With `R = 2` commands (`A`: `dx = +d`, `B`: `dx = d - n`) and 3 width-1 literals, `S_A` and `S_B` are disjoint, so the byte dependency forest consists of 3 unbranching single-byte chains. Therefore `ws-base`, `ws-period`, `ws-coalesce-diag` (`0` merges!), and `wave-bitmap` ALL emit exactly **`n - 3` width-1 spans** (still strictly zero-replay and `peak_frontier = 3`, escaping `all_returns`'s `Omega(n log n)` replay and `Theta(n)` stack).

---

## 2. Escaping Fragmentation: On-the-Fly Tarjan SCC-Condensed Reverse Emission (`scc-ws`)

Instead of propagating narrow literal gaps bottom-up across acyclic commands, consider the **command-level dependency graph `G_cmd`**: directed edge `u -> v` (`v != u`) whenever `C_v cap S_u != emptyset` (`u` depends on `v`). Because `C_0, ..., C_{R-1}` are **pairwise disjoint and already sorted by `lo`**, the forward neighbors of `u` are a contiguous index slice `[v_lo, v_hi)` located in `O(1)` amortized time via a `shift=6` destination directory (`N/64` ints) — **no explicit edge list, no reverse CSR, and no global donor interval tree are built**.

Running iterative **Tarjan SCC on the forward graph** pops SCCs in **direct topological execution order** (every donor SCC executes before any dependent SCC):
1. **Singleton SCC (`|SCC| == 1`):** Execute `C_u` immediately as **one whole-command copy** (`memcpy` if `width <= |dx|`; doubling periodic fill `fill_periodic_{left,right}_exact` if self-overlapping `width > |dx|`, since `S_u \ C_u` is 100% ready!). Zero replay, zero donor-interval tree.
2. **Non-trivial mutual-cycle SCC (`|SCC| >= 2`):** Every byte in `(union_{id in SCC} S_id) \ (union_{id in SCC} C_id)` is guaranteed already written (either a literal or an earlier-completed SCC). Build a tiny SCC-local donor index (`ReusableSccHits`: prefix-max linear scan for `|SCC| <= 32`, reusable segment tree for `|SCC| > 32`) over ONLY the SCC's members and run exact zero-replay whole-span reverse emission (`ws-period`) from those wide complementary ready spans.

### Command-Graph Structure Across 431 Wikidata Blocks (`cmd_graph_431.csv`, `scc_ws_exact.csv`)

- **Total commands:** `3,344,746` (`E = 194,550,320` non-literal bytes, `5,992,410` forward edges, `54` self-loops).
- **Zero-SCC blocks:** **`196 / 431`** blocks have **zero** non-trivial SCCs (100% whole-command copies, zero donor interval tree ever built).
- **Singleton SCCs (whole-command copies):** **`3,229,478` commands (`96.55%`) covering `181,049,011` bytes (`93.06%`)**, mean width **`56.06 B`** (`2,227,505` upstream Kahn-peelable commands = `21.12 MB`; `1,001,973` downstream acyclic commands waiting on an SCC = **`159.93 MB = 82.20%`**!). Notice that naive Kahn peel without Tarjan SCC condensation would trap that `159.93 MB` downstream DAG inside the fallback!
- **Non-trivial cyclic SCCs:** Only **`115,268` commands (`3.45%`)** across `1,811` SCCs (mean size `63.6`, max `1,701`), covering **`13,501,309` bytes (`6.94%`)**, resolved by SCC-local whole-span reverse emission in **`1,259,827` queries / `1,156,424` spans** (mean width **`11.67 B`**, `12,741,977` tree nodes).
- **Span width distribution (`scc-ws`):** **`81.87%`** of all non-literal bytes (`159.28 MB`) are copied in spans of width `>= 64 B` (`56.41%` at `>= 256 B`), and only `0.77%` (`1.50 MB`) at width `1` — compared to `100.00%` width-1 in `ws-base` and `40.47%` width-1 / `0.00008%` `>= 64 B` in `ws-merged-lit`.
- **11,807 synthetic inputs:** `42,572 / 42,614` (`99.90%`) whole-command copies; only `42` cyclic commands and `101` SCC-local spans; 100% byte-exact, `written == E`.
- **Fibonacci `k = 8..27`:** Automatically isolates the 2-command SCC `{A, B}` (`peak_dfs = 2`, `peak_ws_frontier = 2`), writing exactly `n - 3` bytes with zero replay (`k = 24, n = 46,368`: `5.18 ms`; `k = 27, n = 196,418`: `8.98 ms`).

---

## 3. Quantitative Comparison Across All 431 Wikidata Blocks (`209,700,196` bytes)

All exactness assertions (`out == expected`, `crc(out) == c.crc`, `written == E` for zero-replay arms) passed 431/431 blocks, 11,807/11,807 synthetic inputs, and Fibonacci `k = 8..24` (`k = 27` in `scc_attribution.cpp`).
Wall times measured on this 2-vCPU Linux VM (`taskset -c 0`, `g++ -O3 -std=c++17`), 5 rounds (`bench_431.csv`, `scc_attr_431.csv`, `open_1t_vm.csv`); steady-state medians reported below. **Every evaluator pays its own `init_literals` + index/graph build + copy emission.**

| Evaluator | Replay bytes | Donor-index queries | Tree nodes | Copy ops | Mean copy width | Paid emission time (431 blocks, VM 1T) | Speedup vs `byte-rev` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `byte-rev` (`bc5cde4d`) | **0** | 404,250,516 | 10,082,820,984 | 194,550,320 | 1.00 B | ~139,044 ms | 1.0x |
| `ws-base` (unmerged lits) | **0** | 209,695,805 | 3,198,532,251 | 194,550,320 | 1.00 B | ~60,899 ms | 2.3x |
| `ws-merged-lit` (+ period) | **0** | 114,400,616 | 1,756,958,824 | 111,063,378 | 1.75 B | ~37,279 ms | 3.7x |
| `ws-coalesce-diag` (BFS waves) | **0** | 114,397,728 | 1,756,920,835 | 111,063,460 | 1.75 B | — | — |
| `wave-bitmap` (`emit.hpp`) | **0** | (140.17M probes) | — | 68,653,029 | 2.83 B | 2,815.6 ms | 49.4x |
| **`scc-ws-fast` (strict 0-replay)** | **0** | **1,259,827** | **12,741,977** | **4,385,902** | **44.36 B** | **576.2 ms** | **241.3x** |
| **`demand-budget-scc` (bounded)** | +3,932,739 (+2.02%; `<= 2E` Fib) | 0 (Wikidata) / `n-1` (Fib) | 0 (Wikidata) | ~3.4M | ~57 B | **330.6 ms** | **420.6x** |
| `demand-whole` (`5f25620a`) | +3,932,739 (`Ω(n log n)` Fib) | (6.19M edges) | — | ~3.4M | ~57 B | 316.4 ms | — |
| **Context: `5f25620a` constructor** | — | — | — | — | — | 6,017.3 ms | (before emission) |
| **Context: `mibz2` Open 1T (full end-to-end)** | — | — | — | — | — | **706.6 ms** | **(all stages paid)** |

### Fine Stage Attribution of `scc-ws-fast` (`576.2 ms`, rounds 1–3 median, `scc_attr_431.csv`)

| Stage | Median time (ms) | Share | Bytes covered |
|---|---:|---:|---:|
| `init_literals` (`15.15M` literal writes) | 34.3 ms | 6.0% | 15.15 MB (literals) |
| `dir_build` (`shift=6` directory + Tarjan state) | 39.7 ms | 6.9% | — |
| `tarjan_single` (5.99M edges + 3.23M whole-cmd copies) | 271.0 ms | 47.0% | 181.05 MB (93.06%) |
| `scc_prep` (1,811 local donor indices + ready complements) | 21.6 ms | 3.7% | — |
| `scc_ws` (SCC-local reverse-span loop, 1.26M queries) | 209.4 ms | 36.3% | 13.50 MB (6.94%) |
| **Total `scc-ws-fast`** | **576.2 ms** | **100%** | **209.70 MB** |

Note the 11x per-byte cost gap: acyclic whole-command copies (`181.05 MB`) run at `~1.5 ns/byte`, while the `6.94%` cyclic SCC bytes (`13.50 MB`) cost `231.0 ms` (`~17 ns/byte`) under zero-replay interval-tree emission. `demand-budget-scc` avoids that `231 ms` tax on Wikidata by paying `+2.02%` (`3.93 MB`) benign replay inside cyclic SCCs (`330.6 ms` total, `0` switches on 431 blocks) while switching once to `scc-ws-fast` on Fibonacci (`k = 20..27`: trips at `peak_stack = 3`, `n - 3` writes, `0.135 ms` at `n = 6,765`, `8.98 ms` at `n = 196,418`).

---

## 4. Elimination vs Moving / Deferring / Sharing Accounting

| Mechanism | **Eliminated** | **Moved** | **Deferred / Unchanged** |
|---|---|---|---|
| `ws-base` / `ws-merged-lit` vs `byte-rev` | `100%` of per-byte upward `upper_bound` backtracks (`194.55M -> 0`); `48–72%` of donor queries (`404.25M -> 209.70M / 114.40M`); `68–83%` of tree nodes | `O(1)` parent backtrack -> explicit ready-span frontier stack (`peak 180k`) | Global `3.34M`-entry `Hits` tree (`323 ms` build); near-byte fragmentation (`1.75 B` mean); upstream construction, RLE1, CRC |
| **`scc-ws` vs `byte-rev` & `wave-bitmap`** | Global `Hits` interval tree (eliminated completely on `196/431` blocks; shrunk **29x** overall to `115k` cyclic cmds); **`99.69%`** of donor queries (`404.25M -> 1.26M`); **`99.87%`** of tree nodes (`10.08B -> 12.74M`); `100%` of per-byte backtracks; `N`-bit `Ready` bitmap & multi-wave scans (`140.17M` probes); explicit CSR graph construction; `100%` of replay writes (`0` replay) | Global donor tree -> `shift=6` destination directory (`56 KB/block`) + `8 B/cmd` Tarjan state + `5.99M` forward-edge scans (`311 ms`); cyclic `6.94%` bytes -> `1,811` local SCC trees (`231 ms`) | Upstream `Program` construction (`6,017 ms`), `15.15M` literal writes (`34 ms`), random-offset `900 KB` output-buffer copy pass (`~270 ms`), RLE1 expansion, CRC-32 |
| **`demand-budget-scc` vs `demand-whole`** | Worst-case `Omega(N log N)` replay and `Theta(N)` stack on Fibonacci (`<= 2E` writes, `peak_stack <= 3` for `k >= 20`) | Pays `+2.02%` (`3.93 MB`) benign replay on Wikidata to avoid `scc-ws`'s `231 ms` SCC-local tree cost (`330.6 ms` vs `576.2 ms`) | Same upstream construction, literal writes, random-offset output copy pass, RLE1, and CRC-32 |

---

## 5. Implications for the Synthesis Lane & Hardware Decision

1. **Ready-span coalescing (`ws-coalesce`) on placed copy-programs is structurally refuted:** post-wave-0 coalescing recovers only `0.01%` (`10,478` merges on `111.06M` spans) on Wikidata and `0` merges on Fibonacci. Command-level SCC condensation (`scc-ws`) — waiting until all donor commands of an acyclic command complete — is the mathematically right granularity, lifting mean copy width from `1.75 B` to `44.36 B` (`56.06 B` on acyclic commands).
2. **Placed byte-copy `Program` evaluation is NOT where a win over Open lives:** Even at `316–576 ms` emission-only on this VM, a `3.34M`-command / `15.15M`-literal placed copy-program already consumes **45–82%** of matched fully paid `mibz2` Open 1T (`706.6 ms` end-to-end, including Huffman, MTF/RLE2, construction, walk, RLE1, SIMD CRC-32, and delivery) — because it still performs `15.15M` scattered literal writes, `5.99M` dependency edges, and `194.55 MB` of random-offset copies over a `900 KB` buffer exceeding L2 cache.
3. **No i9 workstation run requested:** The VM screen decisively settles both the algorithmic question (`scc-ws` eliminates 99.69% of per-byte lookups; `demand-budget-scc` answers `bc5cde4d`'s open question) and the economic boundary (isolated evaluator optimization cannot yield a paid win over Open without upstream representation change that reduces command/literal count or eliminates random-buffer traversal).

## Reproduction

```bash
bash research/composition-probes/whole-span-reverse-emission/replay.sh --all
```

Raw receipts in this directory: `STATE.md`, `census_431.csv`, `cmd_graph_431.csv`, `scc_ws_exact.csv`, `bench_431.csv`, `scc_attr_431.csv`, `open_1t_vm.csv`, `findings.tsv`.
