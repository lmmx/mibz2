# Width-1 tie-streak batching on the W16 LazyCells phase-splice baseline (T95)

- **Investigation:** `grothendieckian-synthesis--cells-width1-tie-batching`
- **Mechanism:** `cells-width1-tie-streak-batching`
- **Draws on (pinned to `24298cd79e2a39c8675ea9a6dd312d13d5a03c64`):**
  - `docs/journal/2026-12-08-exchange/0848-claude.md` (round 48 tie anatomy & Q1)
  - `docs/journal/2026-12-08-routing-and-spelling/README.md` (08:48Z T95 task definition)
  - `docs/journal/2026-12-08-routing-and-spelling/construction_trace/tie_anatomy.cpp` and `tie_anatomy.txt`
  - `research/synthesis/cells-phase-chain-splice/src/lib.rs` (merged PR #2946 `induce_lazy_splice` baseline, commit `94325fbdeb8111c7b07472704a0b18ee31e4355c`)
  - `src/cells_lazy_induce.rs` and `src/cells_owned.rs` (unchanged production references)

---

## Frozen registration (written before any census, execution or timing)

### 1. Question

On the unchanged `#2946` `induce_lazy_splice` baseline (`LazyCells` with in-place same-winner phase-chain splicing, leaving T96, packets, and `write_owned` untouched):

1. **Exact batch independence, survivor re-entry witnesses, and stopping proof:**
   Round 48 (`tie_anatomy.cpp`) measured **immediate successor reuse** ($d = 1$: 0.60% on 71 Wikidata blocks), which does **not** establish independence across a batch of $m \ge 2$ width-1 ties.
   - What is the **exact necessary and sufficient stopping condition** guaranteeing that $m$ consecutive width-1 tie steps emit bit-for-bit identical joins, arena bytes, rule IDs, primary mark, and post-batch logical state to scalar slot updates?
   - What are the **smallest columns** $(n, p)$ exhibiting survivor re-entry into either tail at distance $d = 1$ (immediate reuse, top and bottom) and at distance $d \ge 2$ (delayed re-entry without immediate $d = 1$ reuse, proving a $d = 1$ guard is unsound), plus primary-mark closure inside a width-1 tie streak?
2. **Real 233-block Wikidata tie-streak & re-entry census:**
   Across all 233 pinned Wikidata blocks (`bench/wikidata.json`, SHA-256 `82f65ace…`, 27,439,756 cells):
   - What fraction of all cuts are ties, width-1 ties, `'fresh`-entry width-1 ties vs post-strict-phase ties?
   - How do `'fresh` width-1 ties split across `induce_lazy`'s four settlement regimes: both settled directly (`na != 0 && nb != 0`), both settled after `BPAD` tag lookup, one-sided stream-born, and two-sided stream-born?
   - What are the streak length distributions (all ties, width-1 ties, settled width-1 ties, and hazard-free independent batches) and exact survivor re-entry rates by distance $d = 1$ vs $d \ge 2$ (top vs bottom) and closures?
3. **Paid executable comparison (guarded batching vs cheaper scalar tie-only control vs unchanged `lazy_splice`):**
   Building a standalone Rust crate in `research/synthesis/cells-width1-tie-batching/` (zero edits to production `src/`, T96, packets, or `write_owned`), compare:
   - **`lazy_splice` (unchanged #2946 baseline):** verbatim `induce_lazy_splice`.
   - **`tie_scalar` (cheaper control):** simple scalar width-1 tie-only loop on top of `lazy_splice` at `'fresh` (continuation on width test only, omitting redundant settled `base[ts+4]` width store, preserving exact scalar slot updates, rule IDs, arena bytes, and `lz.peak`).
   - **`tie_batch` (guarded tie-streak batching):** guarded batch path over settled width-1 ties using the exact stopping condition against scalar slot updates, emitting exact scalar joins and rule IDs, preserving the primary mark, eliminating per-step `base[ts+4]` and $m - 1$ `free`-list `prev` relink stores via bulk chain splice, amortizing budget checks and loop dispatches.
   - **`tie_stream_reuse` (conditional ablation, enabled if census shows ≥ 5% stream-born `'fresh` width-1 ties):** combining the tie-only/batched path with direct in-place relinking of stream-born ties (reusing existing `fa`/`fb` on one-sided stream ties with 0 `take!()`/`give!()` and 3 stores vs 8, and single-`take!()` on two-sided stream ties with 5 stores vs 10).
   Price every guard, store, Callgrind instruction/cache/branch counter (`Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`), and interleaved paired container wall time.

### 2. Closest prior attempts and what changed

- **#2946 (`research/synthesis/cells-phase-chain-splice/`):** Eliminated interior slot relinking in same-winner strict phases (`ra > rb`, `rb > ra`: 35.35% of cuts; −13.94% `Ir` and 0.8816× container induction wall on `induce_lazy`), leaving the 55.18% `ra == rb` tie cuts untouched.
- **Round 48 `tie_anatomy.cpp` (`docs/journal/2026-12-08-routing-and-spelling/construction_trace/`):** Measured tie widths (84.45% width-1), tie streak lengths (mean 6.35), and $d = 1$ immediate successor reuse (0.60%) on 71 Wikidata blocks in an abstract `BandList` simulation without `induce_lazy` settlement, word emission, or delayed batch re-entry analysis.
- **What changed:** We prove the exact multi-step re-entry invariant and stopping condition against `induce_lazy`'s actual slot/stream/pool updates, construct minimal $d = 1$ and $d \ge 2$ counterexamples, run a full 233-block Wikidata census of settled vs stream-born ties and re-entry distances, and price both guarded batching and a cheaper scalar tie-only control directly on top of unchanged `lazy_splice`.

### 3. Form of result sought

- **(a) Exact theorem, stopping proof, and constructive minimal witnesses:** Proof that a batch of $m$ settled width-1 ties is hazard-free iff $\{\text{fa}_0, \dots, \text{fa}_{m-1}\} \cap \{\text{ts}_0, \dots, \text{ts}_{m-1}\} = \emptyset$ (equivalently $\{\text{fb}_i\} \cap \{\text{bs}_j\} = \emptyset$), handling closures ($i = j$), top re-entry ($i < j$), bottom re-entry ($i > j$), and primary mark preservation; plus smallest binary/ternary witnesses for $d = 1$, $d \ge 2$ delayed re-entry, and in-streak primary-mark closure, verified by unit tests showing unguarded and $d = 1$-only batching corrupt output.
- **(b) Full 233-block Wikidata census (`data/wikidata_233_tie_census.tsv`):** Per-block and aggregate counts matching `tie_anatomy.cpp` semantics plus `induce_lazy` settlement split, re-entry distance breakdown ($d = 1$ vs $d \ge 2$), and exact store/relink/dispatch savings.
- **(c) Byte-exact and intermediate-state-exact executable comparison:** Standalone crate verifying exact intermediate logical band state at every tie-streak boundary, bit-for-bit identical arena bytes and rule IDs, and exact decoded output through unmodified `write_owned` across all 39,758 exhaustive small columns (binary $n \le 10$, ternary $n \le 7$, every primary), all 5 guard corpora, and all 431 (including all 233 $\ge 65{,}536$) Wikidata blocks.
- **(d) Priced verdict and i9 admission check:** Deterministic Callgrind (`32K` L1 / `256K` L2 + `--branch-sim=yes`, 24 Wikidata blocks) and 7-round interleaved paired container wall time (233 Wikidata blocks, clearly flagged as container-only, not i9), plus explicit check of i9 queue admission without duplicating queued runs (`bench-cells-step-counters`, `bench-cells-birth-interning`, `bench-release-scaling`).

### 4. Checks and decision rule

- **Correctness (mandatory, 0 failures allowed):**
  - Exact intermediate logical state check (live top-order and bottom-order band sequences, widths, word bytes, primary mark location) on exhaustive small columns (all binary $n \le 10$ every primary, all ternary $n \le 7$ every primary) and real Wikidata sample blocks.
  - Bit-for-bit identical arena bytes, rule records (`rp` offsets and 16-byte rule pairs), cell counts, and final `write_owned` output against unchanged `lazy_splice` and direct LF walk on all 39,758 exhaustive small columns, 21 guard-corpus blocks, and all 431 Wikidata blocks (233 $\ge 65{,}536$ rows).
  - Unit tests asserting that naive unguarded batching and $d = 1$-only guarded batching corrupt the minimal $d = 1$ and $d \ge 2$ witness columns.
- **Measurement (container-only, strictly separated from i9):**
  - Callgrind (`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 --toggle-collect='*induce_*'`) on the same 24 real Wikidata blocks (`every=10`, `min_rows=65536`, 2,979,262 cells) as #2946.
  - 7-round interleaved paired container wall timing across all 233 Wikidata blocks (rotated/reversed arm order, median and `[min, max]` paired ratio vs `lazy_splice`, and direct paired comparison between `tie_batch` and `tie_scalar`).
- **Frozen decision rule:**
  - `CANDIDATE`: 0 correctness/state failures; arm reduces Callgrind `Ir` by $\ge 3\%$ (or `Bcm` by $\ge 5\%$ with `Ir` $\le 1.00\times$) AND achieves paired container induction median ratio $\le 0.97\times$ across $\ge 6/7$ rounds vs `lazy_splice`. Report separately whether `tie_batch` beats or loses to the cheaper `tie_scalar` control.
  - `MIXED / MARGINAL`: exactness passes and relinks/dispatches are reduced, but container wall ratio lies in `(0.97, 1.02)` or `tie_scalar` dominates `tie_batch`.
  - `OBSTRUCTION / BOUNDARY`: guard/store/branch cost makes candidate slower (`> 1.02×`) or increases `Ir` (`> 1.00×`) despite reducing relinks/dispatches.

### 5. Effort budget

One self-contained probe crate under `research/synthesis/cells-width1-tie-batching/`, census & benchmark data TSVs, `findings.tsv`, frontier delta, and clean PR within one session. Zero modifications to production `src/`, T96, packets, `write_owned`, or workstation queue files.

---

## Results

**Verdict under frozen decision rule (registration commit `66310757`):**
- **Guarded width-1 tie-streak batching (`tie_batch_settled`, `tie_batch_all`): `OBSTRUCTION / BOUNDARY`.** Both batched paths are decisively slower than unchanged `#2946` `lazy_splice` on deterministic Callgrind instructions (`+12.44%` and `+14.01% Ir`), data traffic (`+18.9%..+44.4% Dw`, `+27.1%..+38.7% Dr`), branch mispredicts (`+2.3%..+145.1% Bcm`), and 7-round paired container wall time (`1.1342×` and `1.3200×`, `0/7` rounds faster).
- **Cheaper scalar controls (`tie_scalar`, `tie_scalar_relink`): `MIXED / MARGINAL` (dominate batching by 14–33%, but miss the standalone i9 admission gate).** Single-copy `tie_scalar_relink` (testing `ra != rb` before `settle_top!`/`settle_bottom!` and reusing existing slots in place on the 7.20M stream-born `'fresh` ties) achieves **−1.69% `Ir`** (95.21 → 93.60 Ir/cell), **−6.42% `Dw`**, **−10.22% `D1mw`**, **−4.84% `DLmw`**, **−0.85% `Bc`**, and **0.9930× container wall (4/7 faster)**, but the 4-way Case A/B/C/D settlement dispatch adds **+27.08% `Bcm`**, preventing it from clearing the frozen ≥ 3% `Ir` / ≤ 0.97× wall gate.
- **Zero correctness or intermediate-state failures across 40,210 verified columns/blocks:** all 39,758 exhaustive small columns (binary $n \le 10$, ternary $n \le 7$, every primary; exact `'fresh` logical snapshots checked through binary $n \le 8$ and ternary $n \le 6$), all 431 Wikidata blocks (27,447,503 cells; 198 real blocks verified with exact `'fresh` logical snapshots), and all 21 blocks across the 5 guard corpora (`pattern`, `runs`, `text`, `random`, `records`; 8,150,938 cells). All four new arms emit **bit-for-bit identical** arena bytes, rule records (`rp` offsets and 16-byte rule pairs), primary mark, and unmodified `write_owned` output.

---

### A. Exact batch independence theorem, stopping proof, and minimal witnesses

#### Exact stopping condition against scalar `induce_lazy` slot updates

At a `'fresh` boundary in `induce_lazy` (`src/cells_lazy_induce.rs` / `#2946`), every live band $X$ has a unique **canonical band-identity key** $K(X)$:
- if $X$ is settled (occupies paired top slot $t$ and bottom slot $b$ with $\text{base}[t].\text{other} = b \iff \text{bb}[b].\text{top} = t$), then $K(X) = b < \text{ENTRY}$;
- if $X$ is an unsettled stream entry at index $k \in [0, r)$, then $K(X) = \text{ENTRY} \mid k$.

Consider $m$ consecutive `'fresh` steps $i = 0, \dots, m - 1$ reading top band $A_i$ (key $k_{a,i}$, width $r_{a,i}$, word $w_{a,i}$) and bottom band $Z_i$ (key $k_{b,i}$, width $r_{b,i}$, word $w_{b,i}$) without yet committing slot updates. In scalar execution, step $i$ (when $r_{a,i} = r_{b,i} = 1$ and $k_{a,i} \ne k_{b,i}$):
1. Pops $A_i$ from the top tail and $Z_i$ from the bottom tail (neither operation alters `.prev` of any other live band);
2. Emits $c_i = \text{make\_word}(w_{a,i}, w_{b,i})$ (preserving `MARK` automatically since $\text{MARK} = 2^{31} > \text{SMALL} = 16$ forces a 16-byte rule record);
3. Writes survivor $S_i$ into $Z_i$'s top position (existing `ts_i` or `BPAD[k_{b,i}]`) and $A_i$'s bottom position (existing `bs_i` or `BPAD[k_{a,i}]`).

**Theorem (exact batch independence & stopping condition).** Steps $0, \dots, m - 1$ have zero closures and zero RAW/WAR/WAW hazards against scalar slot updates — so deferring all $m$ writes until after gathering $0 \dots m - 1$ emits bit-for-bit identical joins, rule IDs, primary mark, and post-batch logical state — **if and only if**:
1. $r_{a,j} = r_{b,j} = 1$ for all $0 \le j < m$;
2. $k_{a,j} \ne k_{b,j}$ for all $0 \le j < m$ (no closure / primary-mark termination at step $j$);
3. $k_{a,j} \ne k_{b,i}$ and $k_{b,j} \ne k_{a,i}$ for all $0 \le i < j < m$ (no top-tail re-entry of $S_i$ at $Z_i$'s top slot/entry, and no bottom-tail re-entry of $S_i$ at $A_i$'s bottom slot/entry).

Equivalently, $\{k_{a,0}, \dots, k_{a,m-1}\} \cap \{k_{b,0}, \dots, k_{b,m-1}\} = \emptyset$. When specialised to settled slots (`na != 0 && nb != 0`), by the slot bijection $\text{fa}_j = \text{ts}_i \iff \text{bs}_j = \text{fb}_i$, this reduces to `bs_j != fb_j` and `fa_j != ts_i && fb_j != bs_i` for all $0 \le i < j < m$. Moreover, disjointness guarantees $\{\text{fa}_0, \dots, \text{fa}_{m-1}\} \cap \{\text{ts}_0, \dots, \text{ts}_{m-1}\} = \emptyset$, so `base[fa_i].prev == fa_{i+1}` survives intact through all $m$ survivor writes, allowing all $m$ freed slots to be spliced onto `free` in **one** store (`base[fa_{m-1}] = free; free = fa_0`). Whenever a candidate step $m$ triggers any stopping condition (closure, width $\ne 1$, or key collision with $0 \dots m - 1$), rewinding step $m$'s stream/slot cursors (`prev_na`, `prev_nb`, `ti += 1`, `nt[c] += 1`, `kb += 1`) and committing $0 \dots m - 1$ guarantees step $m$ is re-read fresh with all prior survivor updates visible.

#### Minimal constructive witnesses (`src/lib.rs::tests::constructive_counterexamples_d1_and_delayed_d2_reentry`)

Round 48's observed 0.60% (`tie_anatomy.cpp`; 0.533% on all 233 Wikidata blocks) tests only **immediate successor reuse ($d = 1$)** (`a == surv || z == surv`). A sliding $d = 1$ guard is **unsound** for batches of length $m \ge 3$:

| Failure mode | Smallest witness `(L, p)` | Alphabet / $n$ | Why it breaks weaker guards | Verified in unit tests |
|---|---|---|---|---|
| Immediate $d = 1$ bottom re-entry + in-streak mark closure | `[1, 0, 0]`, `p = 1` | binary, $n = 3$ | Step 0 writes $S_0$ to `(t0, b1)`; step 1 hits `fb_1 == b1 == bs_0`; step 2 hits marked closure | Unguarded batcher corrupts output; guarded arms exact |
| Immediate $d = 1$ top re-entry | `[1, 1, 0]`, `p = 0` | binary, $n = 3$ | Step 0 writes $S_0$ to `(t1, b0)`; step 1 hits `fa_1 == t1 == ts_0` | Unguarded batcher corrupts output; guarded arms exact |
| **Strict $d = 2$-only bottom re-entry (single-cycle)** | **`[1, 2, 0, 0, 0]`, `p = 3`** | **ternary, $n = 5$** | Steps 0, 1, 2 have **zero $d = 1$ reuse** (`fa_1 != ts_0`, `fb_1 != bs_0`, `fa_2 != ts_1`, `fb_2 != bs_1`) and no closure, yet `fb_2 == b2 == bs_0` ($d = 2$) | **Sliding $d = 1$-only batcher corrupts output; guarded arms exact** |
| **Strict $d = 2$-only top re-entry (single-cycle)** | **`[2, 2, 2, 0, 1]`, `p = 1`** | **ternary, $n = 5$** | Zero $d = 1$ reuse at steps 1 and 2, yet `fa_2 == ts_0` ($d = 2$) | **Sliding $d = 1$-only batcher corrupts output; guarded arms exact** |
| Strict $d = 2$-only bottom re-entry (binary single-cycle) | `[1, 0, 1, 0, 0, 0]`, `p = 4` | binary, $n = 6$ | Smallest binary column with zero $d = 1$ reuse yet $d = 2$ bottom re-entry | Sliding $d = 1$-only batcher corrupts output; guarded arms exact |
| Strict $d = 2$-only top re-entry (binary single-cycle) | `[1, 1, 1, 0, 1, 0]`, `p = 1` | binary, $n = 6$ | Smallest binary column with zero $d = 1$ reuse yet $d = 2$ top re-entry | Sliding $d = 1$-only batcher corrupts output; guarded arms exact |

---

### B. Real 233-block Wikidata tie-streak, settlement, and re-entry census (`data/wikidata_233_tie_census.tsv`)

Corpus: pinned `bench/wikidata.json` (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 233 blocks $\ge 65{,}536$ rows, 15,141,618 letters, **27,439,756 cells**).

| Quantity | 233-block Wikidata total | Share |
|---|---:|---:|
| Total elementary cuts (`cells`) | 27,439,756 | 100.00% |
| Total ties (`ra == rb = letters - 233`) | 15,141,385 | 55.18% of cells |
| Width-1 ties (`ra == rb == 1`) | 12,745,973 | 84.18% of ties (46.45% of cells) |
| — `'fresh` width-1 ties | 10,971,809 | 86.08% of w1 (39.98% of cells) |
| — Post-strict-phase width-1 ties | 1,774,164 | 13.92% of w1 (6.47% of cells) |
| **`'fresh` width-1 settlement regime split (10,971,809 = 100%):** | | |
| — Direct settled (`na != 0 && nb != 0`) | **1,087,153** | **9.91% of fresh w1 (3.96% of cells)** |
| — Settled after `BPAD` `TAG` lookup | 3,826,987 | 34.88% of fresh w1 (13.95% of cells) |
| — Top settled, bottom raw stream (Case B) | 1,852,443 | 16.88% of fresh w1 (6.75% of cells) |
| — Top raw stream, bottom settled (Case C) | 1,476,736 | 13.46% of fresh w1 (5.38% of cells) |
| — Both raw stream (Case A) | 2,728,490 | 24.87% of fresh w1 (9.94% of cells) |
| **All `'fresh` ties stream-born (Case A + B + C, any width)** | **7,203,223** | **56.42% of fresh ties (26.25% of cells)** |
| — One-sided stream-born (Case B/C: 0 `take`/`give`, 3 vs 8 stores) | 3,922,045 | 30.72% of fresh ties |
| — Two-sided stream-born (Case A: 1 `take`, 0 `give`, 6 vs 10 stores) | 3,281,178 | 25.70% of fresh ties |
| Width-1 tie word kind: inline ($\le 16$ B) / rule or marked | 9,966,046 (78.19%) / 2,779,927 (21.81%) | — |
| Primary mark in width-1 ties / mark closure right after w1 tie | 6,497 / 233 (100% of blocks) | `nonmark_closures = 0` |
| Immediate $d = 1$ tie-survivor reuse (`tie_anatomy.cpp` metric) | 80,744 (top 24,485; bot 56,259) | **0.533%** of 15,141,152 post-tie steps |
| **All `'fresh` w1 streaks / clean hazard-free batches** | 1,978,911 (mean 5.54) / 2,093,500 (mean 5.24) | — |
| **All `'fresh` w1 batch-ending re-entries** | **114,589** | **1.044% of fresh w1 (nearly 2× $d=1$)** |
| — Distance $d = 1$ (top / bot) | 72,833 (20,511 / 52,322) | 63.6% of batch re-entries |
| — **Delayed $d \ge 2$ (total)** | **41,756** | **36.4% of batch re-entries** |
| — Breakdown: $d = 2$ / $d = 3$ / $d = 4..7$ / $d \ge 8$ | 12,235 / 5,653 / 9,218 / 14,650 | — |
| **Direct-settled (`na!=0 && nb!=0`) w1 streaks / clean batches** | 330,378 (mean 3.29) / 391,230 (mean 2.78) | **60,852 re-entries (5.60% — 10× higher!)** |

**Key structural finding:** In `induce_lazy`, **90.09%** of `'fresh` width-1 ties enter with `na == 0` or `nb == 0`. Direct-settled (`na != 0 && nb != 0`) width-1 ties are only **3.96% of all cells**, and suffer a **5.60%** survivor re-entry rate (10× overall) because settled chains are populated by recent survivors. Conversely, **56.42%** of all `'fresh` ties (7.20M = **26.25% of all cells**) have at least one stream-born side where unchanged `lazy_splice` performs redundant `take!()`/`give!()` and slot writes.

---

### C. Deterministic Callgrind L1/L2 + branch pricing (`data/callgrind_24blocks_l2.tsv`)

Geometry: Comet Lake private caches `I1=32768,8,64`, `D1=32768,8,64`, `LL=262144,4,64`, `--cache-sim=yes --branch-sim=yes --collect-atstart=no --toggle-collect='*induce_*'` on the exact same 24 real Wikidata blocks (`every=10`, `min_rows=65536`, **2,979,262 cells**) as `#2946`. Baseline `lazy_splice` reproduces `#2946`'s exact `283,641,061 Ir` to the single instruction.

| Arm | `Ir` (Ir/cell) | `Ir` ratio | `Dr` ratio | `Dw` ratio | `D1mr` ratio | `D1mw` ratio | `DLmr` ratio | `DLmw` ratio | `Bc` ratio | `Bcm` ratio | Objdump insns / stack ops |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`lazy_splice`** (#2946 base) | 283,641,061 (95.21) | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 2,202 / 758 |
| `tie_scalar` (cheaper control) | 282,733,007 (94.90) | 0.9968× | 0.9746× | 0.9652× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0409× | 1.2482× | 5,533 / 1,841 |
| **`tie_scalar_relink`** (single-copy Case A/B/C/D) | **278,850,483 (93.60)** | **0.9831× (−1.69%)** | 1.0082× | **0.9358× (−6.42%)** | 0.9935× | **0.8978× (−10.22%)** | 0.9956× | **0.9516× (−4.84%)** | **0.9915×** | 1.2708× | 2,413 / 813 |
| `tie_batch_settled` (guarded $K=4$, settled) | 318,935,917 (107.05) | 1.1244× (+12.44%) | 1.3869× | 1.1891× | 1.0013× | 1.0030× | 1.0005× | 1.0003× | 1.0575× | 1.0234× | 3,698 / 1,159 |
| `tie_batch_all` (guarded $K=4$, all-mode) | 323,387,010 (108.55) | 1.1401× (+14.01%) | 1.2713× | 1.4442× | 0.9960× | **0.8972× (−10.28%)** | 0.9967× | **0.9501× (−4.99%)** | 1.2590× | **2.4506× (+145.06%)** | 3,467 / 1,149 |

*PC-level spill attribution (documented across iterations):* Early dual-`make_word` versions of `tie_scalar_relink` cut real heap memory ops (`core::ptr` `Dw`) by −15.56% and `D1mw` by −10.19%, yet regressed total `Ir` by +5.49%..+7.95% because `induce_lazy_splice` already saturates x86-64's 14 GPRs (`sub $0x4d8, %rsp` = `nt[256]` + 27 spilled slots), adding +8.8M stack-spill reads. Collapsing `tie_scalar_relink` to share the single `loop` `make_word!` (keeping `if ra != rb { settle_top!(); settle_bottom!(); }`) eliminated the spill regression and delivered **−1.69% `Ir`, −6.42% `Dw`, −10.22% `D1mw`, −4.84% `DLmw`**, though the 4-way settlement split still raised `Bcm` by +27.08%.

---

### D. Interleaved paired container wall timing (`data/container_bench_233blocks.tsv`)

> **Environment warning:** Container-only measurement on a 2-vCPU Intel(R) Xeon(R) CPU @ 2.30 GHz Linux VM (`rustc 1.99.1`, `lto = "fat"`, `codegen-units = 1`, with concurrent swarm peers active on the 2-vCPU host — hence ~1.19 s absolute vs #2946's ~0.51 s idle; strictly separate from i9-10900K workstation evidence).

Summed `induce_ns` across all **233 real Wikidata blocks** (27,439,756 cells), 7 interleaved rounds with rotated/reversed arm order:

| Arm | Median ms | `[min, max]` ms | Paired ratio median `[min, max]` vs `lazy_splice` | Rounds faster |
|---|---:|---|---|---:|
| `lazy_splice` (base) | 1188.36 | `[1099.86, 1238.11]` | 1.0000× (`max/min` 1.1257×) | — |
| `tie_scalar` | 1256.72 | `[1147.25, 1386.83]` | 1.0418× `[0.9539, 1.1772]` | 2 / 7 |
| **`tie_scalar_relink`** | **1146.19** | **`[1086.12, 1346.68]`** | **0.9930× `[0.9030, 1.2244]`** | **4 / 7** |
| `tie_batch_settled` | 1306.57 | `[1247.47, 1413.49]` | 1.1342× `[1.0553, 1.1895]` | 0 / 7 |
| `tie_batch_all` | 1521.02 | `[1451.83, 1598.46]` | 1.3200× `[1.2285, 1.3819]` | 0 / 7 |

---

### E. Why tie batching hits an obstruction where phase splicing (#2946) won, and i9 admission check

1. **Asymmetry between strict phases (#2946) and ties (T95):** In a strict phase (`ra > rb` / `rb > ra`), interior losers $2 \dots k$ already sit in exact destination order in `base` and `bb`, so splicing saves 5–7 cross-buffer loads/stores per cut with zero buffering. In a tie (`ra == rb`), the two popped bands are unrelated (`ts != fa`, `bs != fb`), so the survivor must still link `ts` to `bs` across both buffers on every cut; batching cannot remove those cross-buffer stores, saves only $m - 1$ `free`-list `prev` stores (or dispatch checks), and pays $O(K^2)$ disjointness guards, stack-buffer spills in a register-saturated frame, and 2.45× branch mispredicts (`tie_batch_all`).
2. **What changed in the programme picture:** T95 width-1 tie-streak batching is closed as an **OBSTRUCTION / BOUNDARY** on `induce_lazy_splice` (both settled-only and all-mode). The only positive tie-side mechanism uncovered is the 15-line **scalar** stream-born in-place relink (`tie_scalar_relink`), which eliminates 7.20M `take`/`give` pairs and 36.0M stores (−10.22% `D1mw`, −4.84% `DLmw`, −6.42% `Dw`, −1.69% `Ir`) at the cost of +27.08% `Bcm` — net `MIXED / MARGINAL` on 1 core.
3. **i9 admission check:** Per `bench/cooperative/LIFECYCLE.md` and `frontier.py workstation`, three runnable entries are already queued (`bench-release-scaling`, `bench-cells-step-counters`, `bench-cells-birth-interning`), and `#2946` `lazy_splice` itself is not yet ported into `src/cells_lazy_induce.rs`. Neither batched arm earns an i9 run (`OBSTRUCTION`), and `tie_scalar_relink` misses the frozen standalone gate (`MIXED / MARGINAL`), so **no workstation recipe is queued**. If `#2946` `induce_lazy_splice` is later ported for an 8W/10W i9 diagnostic, `tie_scalar_relink` can optionally be evaluated as a secondary low-write-traffic arm only if multi-worker L3 write-miss pressure (`-10.2% D1mw / -4.8% DLmw`) outweighs its `+27% Bcm`.

---

### F. Reproduce

```sh
# 1. Exhaustive small-column exact state+output verification (39,758 cases) + d=1 & strict d=2 counterexamples
cargo test --release --manifest-path research/synthesis/cells-width1-tie-batching/Cargo.toml -- --nocapture
cargo clippy --release --all-targets --manifest-path research/synthesis/cells-width1-tie-batching/Cargo.toml -- -D warnings

# 2. Extract pinned 233-block Wikidata corpus (SHA-256 82f65ace...)
cargo build --release --manifest-path research/synthesis/cells-width1-tie-batching/Cargo.toml
BIN=research/synthesis/cells-width1-tie-batching/target/release/cells-width1-tie-batching
"$BIN" extract-wikidata <WINDOWS_DIR> <OUT>/wikidata.bz2

# 3. 233-block tie census, 431-block + 5-guard verify, and 7-round paired container bench
"$BIN" census <OUT>/wikidata.bz2 65536 research/synthesis/cells-width1-tie-batching/data/wikidata_233_tie_census.tsv
"$BIN" verify <OUT>/wikidata.bz2 1
for c in research/composition-probes/a6b-aos6fp-ship-i9/corpora/*.bz2 research/pooled-division/corpora/*.bz2; do
  "$BIN" verify "$c" 1
done
"$BIN" bench <OUT>/wikidata.bz2 7 65536 research/synthesis/cells-width1-tie-batching/data/container_bench_233blocks.tsv

# 4. Deterministic Callgrind L1/L2 + branch simulation (24 real Wikidata blocks)
for arm in lazy_splice tie_scalar tie_scalar_relink tie_batch_settled tie_batch_all; do
  valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*induce_*' \
    --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
    "$BIN" callgrind-target "$arm" <OUT>/wikidata.bz2 10 65536
done
```
