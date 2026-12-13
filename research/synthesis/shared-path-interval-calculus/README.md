# Shared Path and Interval Action Calculus for Compressed BWT Evaluation

**Claim:** `grothendieckian-synthesis--shared-path-interval-calculus`
**Mechanism:** `shared-path-interval-action-calculus-memoized-eval`
**Draws on:** `326bdb12` (`research/foundations/two-stacks/README.md`), `1a193581` (`research/foundations/retime/README.md`), `db7b759f` (solitary-side substitution), `13e405de` (all-orders obstruction), `c9db372c` (positive reweighting obstruction), `7f0f274b` (incremental disclosure), and `#3048` (`a7d4bcf71`, direct two-stack paired-span evaluation).

## Summary & Verdict

- **Mathematical synthesis (PROVED + EXECUTABLY CHECKED):** We formulate a typed, length-indexed calculus $\mathcal{A}$ of **shared path and interval actions** defining restriction $A|_{[l,r)}$, concatenation $A \cdot B$, **dual reversals** (state-order reversal $\rho_{\mathrm{st}}$ vs contravariant byte-order reversal $\rho_{\mathrm{byte}}$), path composition $P \circ \Phi$, and periodic wrap $\mathsf{Pow}(C, k, r)$, together with **direct output-buffer self-referential evaluation** (post-order `first_pos` memoization and bidirectional functional-graph state-span restriction directly inside `out`).
- **Sharing survives evaluation (EXECUTABLE WITNESS):** On the primitive 11-symbol `13e405de` all-orders obstruction family ($k = 65, m = 4096, n = 270{,}400, R = 4{,}225$; solitary-side lower bound $270{,}399$ binary products), rule-level sharing (`E1`) gets **0 hits** ($274{,}559$ hops = $\Theta(n)$) because all $4{,}160$ rules are distinct, whereas bidirectional state-span restriction (`E2`) collapses evaluation to **$12{,}608$ state hops ($2.98 R$, 21.8× fewer)** with **96.88% of output bytes emitted by bulk `memcpy`** directly from `out`. On a 900,000-slot feedback cycle, on-the-fly cycle doubling collapses $899{,}999$ steps to **2 state hops + 1 doubling copy** ($899{,}998$ bytes). On a 22-level Fibonacci DAG under a 300-level unary chain ($28{,}957$ bytes, $321$ rules), every rule is expanded **at most once** ($321$ expansions, $642$ hops) with **zero** unary-skip prepass.
- **Wikidata evaluation (431/431 blocks byte- & CRC-32 exact; 233 large blocks = 209.70 MB, 2-vCPU Xeon 2.30 GHz VM 1T):**
  - **Against `Reader<8>` (`326bdb12`):** Direct forward `(F,B)`-swap + lazy 4-byte `first_pos[j]` output-buffer memoization (`E1_Rule_h0`) **eliminates 5 full passes** (forward/backward packed-prefix tables, missing-prefix DFS, unary-skip pass, and final buffer reversal), cuts temporary memory by **97.1%–97.4%** across all five thresholds (`1,216.83 -> 31.52 MB` at $t=0$; `149.56 -> 4.25 MB` = `18.7 KiB/block` at $t=16$), and cuts `prep + lap + rule_eval` by **-44.3% to -58.2%** at every threshold (`4,119.55 -> 1,739.86 ms` at $t=0$; `2,188.40 -> 1,219.02 ms` at $t=16$). At $t=16$, pure compressed-rule evaluation of all 209.70 MB takes **271.16 ms** (`773 MB/s` 1T, **6.77× faster** than unmemoized direct forward `E0` at `1,835.32 ms`), resolving `#3048`'s `t=16` loss without any auxiliary phrase-spelling buffer.
  - **Against production `mibz2::decode` (SCOPED STOP for standalone two-stack pipeline; no i9 dispatch):** Full end-to-end `mibz2::decode` (1T) runs in **922.53 ms** on this exact VM. Two external bottlenecks remain untouched by evaluator sharing: two-stack construction (`solve_ms` = `1,232.54 ms` at $t=16$, `6,289.22 ms` at $t=0$) and the 1-lane external terminal walk (`lap_ms` = `946.46 ms` at $t=16$, `668.05 ms` at $t=8$), each exceeding or matching full `mibz2::decode` on its own.

---

## 1. The Algebraic Calculus $\mathcal{A}$ of Shared Path & Interval Actions

### Objects and Denotation
Every action $A \in \mathcal{A}$ carries an exact byte length $|A| \in \mathbb{N}$ and denotes a byte string $\llbracket A \rrbracket \in \Sigma^{|A|}$:

1. **Literal:** $\mathsf{Lit}(w)$ for $w \in \Sigma^*$, $|A| = |w|$, $\llbracket \mathsf{Lit}(w) \rrbracket = w$.
2. **Functional-Graph Path Action:** Given a finite partial function (directed pseudoforest) $f: S \rightharpoonup S$ and a lower-level action map $\Phi: S \to \mathcal{A}$ (strictly acyclic across levels):
   - Forward path: $\mathsf{Path}(f, u, d, \Phi)$ denotes $\prod_{i=0}^{d-1} \llbracket \Phi(f^i(u)) \rrbracket$.
   - State-reversed path: $\rho_{\mathrm{st}}(\mathsf{Path}(f, u, d, \Phi))$ denotes $\prod_{i=d-1}^{0} \llbracket \Phi(f^i(u)) \rrbracket$ (reversing state order while keeping each state's internal spelling forward — exact semantics of two-stacks' `up` / $B$-leg).
3. **Concatenation:** $A \cdot B$, $|A \cdot B| = |A| + |B|$, $\llbracket A \cdot B \rrbracket = \llbracket A \rrbracket \llbracket B \rrbracket$.
4. **Interval Restriction (Slice):** $A|_{[l, r)}$ for $0 \le l \le r \le |A|$, $|A|_{[l,r)}| = r - l$, $\llbracket A|_{[l,r)} \rrbracket = \llbracket A \rrbracket[l..r)$.
5. **Byte-Order Reversal:** $\rho_{\mathrm{byte}}(A)$, $|\rho_{\mathrm{byte}}(A)| = |A|$, $\llbracket \rho_{\mathrm{byte}}(A) \rrbracket = \llbracket A \rrbracket^{\mathrm{rev}}$.
6. **Periodic Wrap (Cycle Power):** $\mathsf{Pow}(C, k, r)$ for $k \ge 0$, $0 \le r < |C|$, denoting $\llbracket C \rrbracket^k \cdot \llbracket C \rrbracket[0..r)$.

### Compatible Laws (Proved & Checked)

| Law | Statement | Consequence | Status |
|---|---|---|---|
| **Law 1 (Restriction Fusion)** | $(A|_{[l_1,r_1)})|_{[l_2,r_2)} = A|_{[l_1+l_2,\, l_1+r_2)}$, $A|_{[0,|A|)} = A$, $A|_{[l,l)} = \varepsilon$ | Nested slicing collapses in $O(1)$ without touching spelling; defeats `13e405de` binary-product blowup. | Proved & checked (2,000 random tests) |
| **Law 2 (Restriction over Concat)** | $(A \cdot B)|_{[l,r)} = A|_{[l,\min(r,|A|))} \cdot B|_{[\max(0,l-|A|),\max(0,r-|A|))}$ | Slices cross concatenation boundaries cleanly without materializing $A \cdot B$. | Proved & checked (2,000 random tests) |
| **Law 3 (Contravariant $\rho_{\mathrm{byte}}$ & $(F,B)$-Swap)** | $\rho_{\mathrm{byte}}(\rho_{\mathrm{byte}}(A)) = A$; $\rho_{\mathrm{byte}}(A \cdot B) = \rho_{\mathrm{byte}}(B) \cdot \rho_{\mathrm{byte}}(A)$; $\rho_{\mathrm{byte}}(A|_{[l,r)}) = \rho_{\mathrm{byte}}(A)|_{[|A|-r,|A|-l)}$; $\rho_{\mathrm{byte}}(c) = c$. For any two-stack rule $R = \mathsf{Path}(F, u_F, d_F, \Phi) \cdot \rho_{\mathrm{st}}(\mathsf{Path}(B, u_B, d_B, \Phi))$, $\rho_{\mathrm{byte}}(R) = \mathsf{Path}(B, u_B, d_B, \rho_{\mathrm{byte}} \circ \Phi) \cdot \rho_{\mathrm{st}}(\mathsf{Path}(F, u_F, d_F, \rho_{\mathrm{byte}} \circ \Phi))$. | Pushing $\rho_{\mathrm{byte}}$ inductively to level-0 single-byte leaves swaps $F$ and $B$ at every level and **eliminates the full-buffer reversal pass** (`reverse(s)`). | Proved & checked (2,000 random + 431 Wikidata blocks) |
| **Counterexample 3b ($\rho_{\mathrm{st}}$ vs $\rho_{\mathrm{byte}}$)** | $\rho_{\mathrm{st}}$ and $\rho_{\mathrm{byte}}$ do **not** commute when state labels have length $\ge 2$ and are non-palindromic: on `0("AB") -> 1("CD")`, $\rho_{\mathrm{byte}}(\rho_{\mathrm{st}}(P)) = \text{"BADC"}$, whereas $\rho_{\mathrm{st}}(P \circ \rho_{\mathrm{byte}}) = \text{"DCBA"}$. | Confusing the two reversals breaks multi-level correctness; keeping them distinct yields the exact $(F,B)$-swap. | Proved & checked (`test_calculus.cpp`) |
| **Law 4 (Composition Restriction)** | $\mathsf{Path}(f, u, d, \Phi)|_{[l,r)}$ splits into at most one entry suffix slice, one whole-state interior subpath, and one exit prefix slice (identically for $\rho_{\mathrm{st}}$). | Partial slices of composite paths remain inside $\mathcal{A}$. | Proved & checked (4,000 random tests) |
| **Law 5 (Functional-Graph Positivity vs `c9db372c`/`1a193581`)** | On a partial function $f: S \rightharpoonup S$, every finite path $(u, d)$ is unique and every subpath restriction $P(u, d)|_{[0, L')}$ is a **positive** contiguous slice of a materialized output span (`[anchor, anchor+L')` for $B$-legs; `[anchor-L', anchor)` for $F$-legs), with zero free-group cancellation or gauge inequalities. | Explains why two-stack functional splitting bypasses the positive-reweighting floor (`30.32M` in `c9db372c`, NP-hard optimization in `1a193581`): global vertex potentials fail across arbitrary overlap-graph merges, while directed pseudoforests are automatically positive. | Proved & checked (Suite 2 + 431 Wikidata blocks) |
| **Law 6 (Tree-Disjoint Post-Order Output Memoization & Cycle Doubling)** | Direct two-sided interval evaluation writes `B`-leg left-to-right from `pos` and `F`-leg right-to-left from `pos + len`. The call tree partitions `out[0..k)` into pairwise disjoint target intervals. Recording `first_pos[j] = pos` (and `span[s]`) **post-order** guarantees that every subsequent `memcpy` reads a fully written, strictly non-overlapping slice of `out`. On a cycle of period $P$ bytes, doubling `memcpy` (forward `double_copy_fwd`, backward `double_copy_bwd`) emits $k$ turns + remainder in $O(\log k)$ non-overlapping bulk copies. | **Eliminates `#3048`'s `down_stack` (221–248M second-walk hops), eliminates `Reader<8>`'s 4 preparation passes, requires zero auxiliary dictionary byte buffer, and makes sharing survive evaluation.** | Proved & ASan/UBSan verified (17,240 Wikidata decodes + 8,138 small/random checks) |

---

## 2. Executable Witness: Sharing Survives Evaluation (`13e405de` & Stress Suites)

Verified under GCC `-std=c++20 -O1 -g -fsanitize=address,undefined -fno-sanitize-recover=all` (`test_calculus.cpp`, 0 errors):

- **Suite 1 (Laws 1–6):** 18,000 randomized algebraic law checks + explicit $\rho_{\mathrm{st}}$ vs $\rho_{\mathrm{byte}}$ non-commutativity witness.
- **Suite 2 (`13e405de` All-Orders Obstruction — 11-symbol primitive family, $k = 1 + 2^{4h+2}, m \ge k$):**

| $k$ | $m$ | $n$ | $R$ | Solitary-side LB ($km+m+k-2$) | Two-stack rules | `E0` hops (no sharing) | `E1_h0` hops (rule memo) | **`E2_h0` hops (path-span memo)** | `E2` span hits | `E2` rule hits | `E2` bytes via `memcpy` |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 5 | 16 | 100 | 25 | 99 | 20 | 119 | 119 | **65** | 15 | 0 | 54.00% |
| 5 | 64 | 388 | 73 | 387 | 68 | 455 | 455 | **209** | 63 | 0 | 63.40% |
| 5 | 256 | 1,540 | 265 | 1,539 | 260 | 1,799 | 1,799 | **785** | 255 | 0 | 65.84% |
| 65 | 65 | 4,354 | 194 | 4,353 | 129 | 4,482 | 4,482 | **518** | 124 | 0 | 91.04% |
| 65 | 256 | 16,960 | 385 | 16,959 | 320 | 17,279 | 17,279 | **1,088** | 315 | 0 | 95.47% |
| 65 | 1,024 | 67,648 | 1,153 | 67,647 | 1,088 | 68,735 | 68,735 | **3,392** | 1,083 | 0 | 96.59% |
| 65 | 4,096 | 270,400 | 4,225 | 270,399 | 4,160 | 274,559 | 274,559 | **12,608** ($2.98 R$) | 4,155 | 0 | **96.88%** |

**Sharp three-way separation:** On `13e405de`, every rule is distinct (`rule_hits = 0`), so **rule-only memoization (`E1`) gets 0% hits** and degrades to $\Theta(n) = 274{,}559$ hops. Only **interval-restricted shared-path evaluation (`E2`)** preserves sharing across distinct rules, collapsing hops to $2.98 R$ ($21.8\times$ fewer at $k=65, m=4096$).

- **Suite 3a (22-level Fibonacci DAG + 300-level unary chain, 28,957 bytes, 321 rules):** `E1` performs 321 first-time rule expansions (1 per rule), `E2` takes 642 hops, byte-exact with zero unary-skip pass.
- **Suite 3b (900,000-slot feedback cycle):** `E2` takes **2 state hops + 1 cycle double** (`899,998` bytes), byte-exact.
- **Suite 3c (Dual F+B multi-state cycle, 503 + 402 steps):** `E2` takes **20 state hops + 2 cycle doubles**, byte-exact.
- **Suite 4 (Exhaustive binary $n \le 10$ + 500 random multi-alphabet columns across $t \in \{0,1,2,4,16\}$):** **8,138** end-to-end exact checks against dense `oracle(L, p)`.

---

## 3. Pinned Wikidata Corpus Dissection (431 Blocks; 233 Large Blocks = 209.70 MB)

**Corpus pin:** `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (431 blocks, 209,700,196 decoded bytes; 233 large blocks $n > 500{,}000$, 209,697,662 inverse bytes).
**Exactness:** All 8 arms × 5 thresholds × 431 blocks (**17,240 block decodes**) verified 100% byte-exact against `Ref_Reader8` and CRC-32 exact against `b.crc` with assertions enabled (`--verify`).
**Host:** 2-vCPU Intel Xeon @ 2.30 GHz (L1d 32 KiB, L2 256 KiB, L3 45 MiB). End-to-end `mibz2::decode` (1T default, 5 runs) median: **922.53 ms** (`885.08`–`937.88 ms`).

### 3a. Wall-Clock Breakdown (3-Round Median, 233 Large Blocks, `wikidata_bench.csv`)

Note: `rle_crc_ms` (~1,375 ms across all C++ arms) is the shared unoptimized scalar reference RLE1+CRC32 checker; pre-RLE1 inversion evaluation is `prep_ms + lap_ms + rule_eval_ms`.

| `t` | Arm | `solve_ms` | `prep_ms` | `lap_ms` | `rule_eval_ms` | **`prep+lap+eval` (ms)** | vs `Ref` | `temp_MB` (per block) |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| **0** | `Ref_Reader8` | 6,289.22 | 2,996.99 | 0.00 | 1,122.56 | 4,119.55 | 1.00× | 1,216.83 (5.22 MB) |
| **0** | `E0_NaiveFwd` | 6,289.22 | 0.01 | 0.89 | 3,411.26 | 3,412.16 | -17.2% | 0.00 |
| **0** | **`E1_Rule_h0`** | 6,289.22 | **6.47** | 0.81 | **1,732.58** | **1,739.86** | **-57.8% (2.37×)** | **31.52 (135 KiB)** |
| **0** | `E1_Rule_h8` | 6,289.22 | 13.22 | 0.83 | 1,823.94 | 1,837.99 | -55.4% | 64.03 (275 KiB) |
| **0** | `E2_Span_h8_s16` | 6,289.22 | 162.38 | 0.85 | 2,896.70 | 3,059.93 | -25.7% | 1,043.65 (4.48 MB) |
| **1** | `Ref_Reader8` | 3,932.51 | 1,643.20 | 0.00 | 1,590.08 | 3,233.28 | 1.00× | 797.84 (3.42 MB) |
| **1** | **`E1_Rule_h0`** | 3,932.51 | **11.75** | 371.45 | **968.99** | **1,352.19** | **-58.2% (2.39×)** | **23.26 (100 KiB)** |
| **4** | `Ref_Reader8` | 1,931.50 | 707.44 | 0.00 | 1,625.18 | 2,332.62 | 1.00× | 341.04 (1.46 MB) |
| **4** | **`E1_Rule_h0`** | 1,931.50 | **8.38** | 554.30 | **435.75** | **998.43** | **-57.2% (2.34×)** | **9.75 (42 KiB)** |
| **8** | `Ref_Reader8` | 1,692.25 | 517.82 | 0.00 | 1,729.19 | 2,247.01 | 1.00× | 239.61 (1.03 MB) |
| **8** | **`E1_Rule_h0`** | 1,692.25 | **2.27** | 668.05 | **330.28** | **1,000.60** | **-55.5% (2.25×)** | **6.69 (29 KiB)** |
| **16** | `Ref_Reader8` | 1,232.54 | 314.51 | 0.00 | 1,873.89 | 2,188.40 | 1.00× | 149.56 (642 KiB) |
| **16** | `E0_NaiveFwd` | 1,232.54 | 0.01 | 950.90 | 1,835.32 | 2,786.23 | +27.3% | 0.00 |
| **16** | **`E1_Rule_h0`** | 1,232.54 | **1.40** | 946.46 | **271.16** | **1,219.02** | **-44.3% (1.80×)** | **4.25 (19 KiB)** |
| **16** | `E1_Rule_h16` | 1,232.54 | 4.31 | 913.37 | 287.21 | **1,204.89** | **-44.9% (1.82×)** | 17.12 (73 KiB) |
| **16** | `E2_Span_h8_s16` | 1,232.54 | 25.84 | 932.60 | 363.48 | 1,321.92 | -39.6% | 120.82 (519 KiB) |

### 3b. Structural Sharing & Back-Copy Distance Census (`wikidata_stats.csv`)

| `t` | Arm | Rule calls | State hops | Leaf bytes | Inline bytes | Rule `memcpy` bytes | Span `memcpy` bytes | Copy $>64$B bytes | L1 ($\le$32K) copies | L2 ($\le$256K) copies | L3 ($>$256K) copies |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **0** | `E0_NaiveFwd` | 47.79M | 257.48M | 209.70M | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| **0** | `E1_Rule_h0` | 23.13M | 56.15M | 33.03M | 0 | 176.67M (84.3%) | 0 | 50.24M | 2.65M | 4.09M | 8.18M |
| **0** | `E1_Rule_h16` | 23.13M | 56.15M | 33.03M | 62.97M | 113.71M (54.2%) | 0 | 50.24M | 0.56M | 0.62M | **1.08M** |
| **0** | `E2_Span_h0_s1` | 9.49M | **26.59M** | 17.11M | 0 | 23.43M | **167.95M** (80.1%) | **118.32M** | 2.09M | 2.12M | 3.43M |
| **8** | `E1_Rule_h0` | 6.66M | 7.75M | 21.48M | 0 | 188.21M (89.8%) | 0 | 138.35M | 1.37M | 1.56M | 2.03M |
| **8** | `E2_Span_h0_s1` | 5.03M | **3.48M** | 18.83M | 0 | 173.94M | 16.91M | 143.79M | 1.40M | 1.32M | 1.69M |
| **16** | `E0_NaiveFwd` | 48.49M | 231.62M | 209.70M | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| **16** | `E1_Rule_h0` | 6.53M | 4.53M | 24.56M | 0 | 185.14M (88.3%) | 0 | 126.18M | 1.30M | 1.66M | 2.52M |
| **16** | `E1_Rule_h16` | 6.53M | 4.53M | 24.56M | 20.26M | 164.88M (78.6%) | 0 | 126.18M | 0.32M | 0.55M | **0.83M** |
| **16** | `E2_Span_h0_s1` | 5.71M | **2.14M** | 23.00M | 0 | 178.51M | 8.19M | 128.56M | 1.34M | 1.55M | 2.39M |

---

## 4. Elimination vs Moving, Deferring, or Sharing the Cost

| Operation / Pass / Representation | Classification | Evidence & Mechanism |
|---|---|---|
| `Reader<8>` 4 preparation passes (`front`, `back`, `prefix_up` DFS, `skip` unary pass; 314–2,997 ms, 150–1,217 MB) | **GENUINELY ELIMINATED** | Replaced by a single lazy 4 B/rule `first_pos[j]` array (`4.25–31.52 MB`, `1.4–6.5 ms` zero-init). No prepass over unreachable or once-used rules. |
| Final full-buffer reversal (`reverse(s.begin(), s.end())`) | **GENUINELY ELIMINATED** | Eliminated algebraically by Law 3 ($\rho_{\mathrm{byte}}$ $(F,B)$-swap involution) pushing reversal to invariant single-byte leaves. |
| `#3048` second-walk `down_stack` (221.6–248.4M hops, 886–993 MB) | **GENUINELY ELIMINATED** | Two-sided interval fill (`B` L$\to$R, `F` R$\to$L directly into `out[pos..pos+len)`) visits each state once; post-order memoization stays non-overlapping by tree disjointness. |
| Re-expansion of long rules ($>16$ B) and overlapping shared paths (`13e405de`) | **GENUINELY ELIMINATED** | At $t=16$, `164.88 MB` (78.6%) is emitted by `1.70M` `memcpy`s averaging **96.9 B/copy** (`0.83M` L3-distance reads = 1 per 252 decoded bytes), cutting `rule_eval_ms` **6.77×** (`1,835 -> 271 ms`). On `13e405de`, `E2` cuts hops **21.8×** ($\Theta(n) \to 2.98 R$). |
| Auxiliary phrase-spelling buffer (`#3048`'s 30.2 MB `report_inline16_slab` / Open's `spelling` buffer) | **ELIMINATED BY SHARING `out`** | `out` itself serves as the materialized dictionary via post-order `first_pos[j]`; zero extra byte buffer. |
| Short-rule ($\le 8$ B) back-copies in `E1_Rule_h0` (`11.00M` at $t=0$, `3.15M` at $t=16$) | **MOVED (NOT ELIMINATED)** | Moves dependent reads from `book` into L2/L3-distance `out`. Inlining $\le 16$ B cuts L3 back-copies **7.6×** at $t=0$ (`8.18M -> 1.08M`) and **3.0×** at $t=16$ (`2.52M -> 0.83M`), but only improves wall-clock when the larger memo table stays L1/L2-resident ($t=16$). |
| Cross-rule span cache `E2_Span` on Wikidata (`44 B/state`, `121–1,044 MB`) | **TRADED FOR CACHE BLOAT (STOP ON WIKIDATA)** | Cuts state hops another 2.1× (`56.15M -> 26.59M` at $t=0$; `4.53M -> 2.14M` at $t=16$), but on Wikidata `E1` already captures 84–90% of bytes in 4 B/rule, so the 33× larger span table loses in wall-clock (`2,897` vs `1,733 ms` at $t=0$; `363` vs `271 ms` at $t=16$). Asymptotically required only on low-rule-reuse / long-shared-subpath regimes (`13e405de`). |
| Two-stack construction (`solve_ms`: 1,233–6,289 ms) and external 1-lane walk (`lap_ms`: 946 ms at $t=16$) | **UNTOUCHED (DOMINANT WALLS)** | Together 2,179 ms at $t=16$ vs 922.53 ms full `mibz2::decode` 1T. No standalone i9 benchmark is justified until construction and external traversal drop below Open. |

---

## 5. Joint Opportunity & Next Question

At $t=16$, `E1_Rule_h0` decodes all 209.70 MB of interior words in **271.16 ms** (`1.16 ms/block`, `773 MB/s` 1T on a 2.3 GHz Xeon VM) with **18.7 KiB/block** of L1-resident metadata and **zero separate dictionary buffer**. The remaining bottleneck in the two-stack pipeline is **not** rule evaluation — it is construction (`1,232.54 ms`) and the 1-lane external terminal walk (`946.46 ms`).

**Next discriminating question (without forcing a standalone two-stack decoder):** Can Open's existing 4-lane walk + thick-strip elimination (or a faster contact selector) replace explicit `spelling` dictionary materialization with **direct output-buffer `first_pos` back-copies** (bounded per lane to stay thread/lane-disjoint without cross-lane races), testing whether eliminating `spelling` construction and storage recovers net wall time inside Open's 4-lane budget?

---

## 6. Reproduction

```sh
# 1. Exhaustive algebraic laws + 13e405de obstruction + cycle/unary stress + 8,138 small/random checks (ASan + UBSan)
g++ -std=c++20 -O1 -g -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all \
    research/synthesis/shared-path-interval-calculus/test_calculus.cpp -o /tmp/test_calculus
/tmp/test_calculus

# 2. Pinned Wikidata 431-block verification, structural census, and 3-round wall-clock bench
# (Requires wikidata.ent extracted via research/foundations/connection-halving/entropy.rs from pinned wikidata.bz2
#  SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915)
g++ -std=c++20 -O3 research/synthesis/shared-path-interval-calculus/wikidata_bench.cpp -o /tmp/wikidata_bench
/tmp/wikidata_bench --verify /path/to/wikidata.ent
/tmp/wikidata_bench --stats  /path/to/wikidata.ent > wikidata_stats.csv
/tmp/wikidata_bench --bench  /path/to/wikidata.ent 3 > wikidata_bench.csv
```
