# I–Köppl Splay-Tree & RLSLP Power-Tag Phase Jump in Cells

- **Investigation:** `grothendieckian-synthesis--cells-splay-rlslp-phase-jump`
- **Mechanism:** `cells-splay-rlslp-power-tag-phase-jump`
- **Base:** `origin/master` `08cc8d821e` (9 December 2026)
- **Draws on (provenance only):**
  - `docs/journal/2026-12-08-exchange/0212-claude.md@08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (Q2: can phase length be computed without reading every loser width?)
  - `docs/journal/2026-12-08-exchange/0212-chatgpt.md@08cc8d821e161d7d70af8f5d75ad443c85e98ffc`
  - `docs/journal/2026-12-08-routing-and-spelling/emission_envelope/same_winner_phases.py@08cc8d821e161d7d70af8f5d75ad443c85e98ffc`
  - `src/cells.rs@08cc8d821e161d7d70af8f5d75ad443c85e98ffc`
  - `src/cells_owned.rs@08cc8d821e161d7d70af8f5d75ad443c85e98ffc`
  - External source: Tomohiro I & Dominik Köppl, *Monotone Enumeration of Minimal Unique Substrings in Compressed Space* (`arXiv:2612.07135v1`, Section 4.5, Lemmas `lem:phase`, `lem:phases`, `lem:accel`; exposition `https://arc.spin.systems/exp/2026/12/mus-staircase/#post-10`).
- **Scope note:** Does not redo the 02:12Z phase census or T92 per-cut cost attribution. Focuses strictly on transferring I–Köppl's actual quotient/remainder + ordered-boundary + lazy-tag phase jump to Cells' non-commutative string-recipe construction, with exact stopping proofs, executable Rust prototypes, separated read/write/build/maintenance accounting, and a scan-necessity witness for the existing slot-list layout.

---

## Frozen Investigation Specification

### Question

Can I–Köppl's two-splay-tree phase jump (`arXiv:2612.07135v1` §4.5: $\kappa = \lfloor(|\gamma|-1)/|Z|\rfloor$ complete rotations plus ordered-boundary predecessor search for the longest legal partial suffix $V$) transfer from scalar additive weights to Cells' non-commutative string-recipe construction using associative lazy RLSLP power-tags $(L, R)$ without reading every loser width or writing every loser slot?

Specifically:
1. **Exact jump & stopping boundaries:** Where exactly do marks (`MARK`, comparing mark-crossing vs mark-stopping), ties (`ra == rb`), winner changes (`|z*| > |gamma|'`), and multi-cycle self-closures (`bs == sb`, $|Z| = 0$) stop the jump?
2. **Exact equivalence to elementary replay:** Does the phase-jump engine match elementary `Cells` step-by-step replay on final band order, band widths, primary-row offset, and byte-exact decoded output (and what is the emitted RLSLP power-tag recipe vs elementary binary DAG)?
3. **Separated cost accounting (charged in full):** Charging initial boundary construction, per-phase maintenance, tag composition/pushdown, and writer expansion, and counting **width reads** and **slot/node writes** separately, how do (a) I–Köppl's two-splay-tree structure (mark-crossing and mark-stopping) and (b) a flat chunked/B-tree ordered-boundary structure compare against elementary `Cells` on both all 233 real Wikidata blocks and high-$\kappa$ / budget-refused blocks?
4. **Scan-necessity witness:** Why must the existing `src/cells.rs` singly-linked backward slot layout (`prev` pointers only, with recycled offsets) still scan $\Omega(|Z|_{\text{bands}})$ / $\Omega(|V|_{\text{bands}} + 1)$ loser widths?

### Form of Result Sought

- **(a) Formal proofs & stopping taxonomy:** exact quotient/remainder invariant, mark-width invariance ($w(m)=1$), associative $(L, R)$ two-tree tag commutativity, mark-crossing primary-offset invariance vs mark-stopping $\Theta(n)$ counterexample, and minimal scan-necessity witness for `src/cells.rs`.
- **(b) Executable Rust prototype & verifier** inside `research/synthesis/cells-splay-rlslp-phase-jump/` implementing four exact engines (`ElemCells`, `SplayCross`, `SplayStop`, `BTreeCross`) with separated instrumentation counters and byte-exact output writers.
- **(c) Deterministic verification & empirical cost table** across (i) exhaustive small BWT columns (primitive + multi-cycle, every primary index), (ii) adversarial high-$\kappa$, tie-chain, mark-in-$Z$, and interleaved-direction witnesses, and (iii) all 233 real Wikidata blocks (`corpora/wikidata.bz2`, SHA-256 `82f65ace...`).
- **(d) Clear verdict** stating whether ordered-boundary phase jumping pays on real Wikidata blocks or is an obstruction whose win is confined to high-$\kappa$ / budget-refused regimes, and what that changes for the programme.

### Checks Establishing the Result

1. **Exhaustive phase-boundary & byte-exact check:** 0 mismatches in band order, band widths, primary-row offset, and decoded bytes across all binary BWT columns $n \in [2..11]$ (every $p \in [0..n)$) and ternary BWT columns $n \in [2..7]$ (every $p \in [0..n)$), covering primitive and multi-cycle inputs.
2. **Adversarial boundary suite:** explicit verified witnesses for (i) mark-crossing vs mark-stopping separation (`a^k b a^{k-1}`), (ii) exact tie landing (`|z*| == |gamma|'`), (iii) winner-change landing (`|z*| > |gamma|'`), (iv) multi-cycle self-closure (`bs == sb`), (v) interleaved top/bottom lazy $(L, R)$ tag composition, and (vi) `src/cells.rs` scan-necessity & static-offset invalidation.
3. **233-block real Wikidata verification & separated cost ledger:** 233/233 byte-exact matches against `mibz2` decoding; exact deterministic counts of `init_width_reads`, `init_node_writes`, `induce_width_reads`, `induce_slot_writes`, `tag_pushes`, `tag_composes`, `rule_writes`, `phases`, `full_rot_phases`, `sum_kappa`, `writer_nodes`, and release-mode paired wall-clock time vs shipped `Cells`.

### Effort Budget

One bounded autonomous session (≤ 3 hours): mathematical specification, self-contained Rust prototype + exhaustive/adversarial verifier, full 233-block Wikidata measurement, reproducible `run.sh`, concise README & delta, PR and clean departure. No production `src/` changes.

---

## Results

**Verdict: EXACT TRANSFER PROVED & IMPLEMENTED; DECISIVE OBSTRUCTION ON REAL WIKIDATA (`11.7×`–`6.7×` SLOWER THAN ELEMENTARY CELLS, `60.1×`–`37.3×` MORE WIDTH READS, `25.7×`–`15.8×` MORE SLOT WRITES); EXACT WORST-CASE RESCUE ONLY FOR LOW-RUN / HIGH-$\kappa$ BUDGET-REFUSED BLOCKS.**

### 1. Exact Transfer & Stopping Taxonomy (Proved and Checked)

Let $T_{\text{top}}$ (`side 0`) and $T_{\text{bot}}$ (`side 1`) be the two live band orders with positive band widths summing to the active domain $m$, and let $A = \text{last}(T_{\text{top}})$ and $B = \text{last}(T_{\text{bot}})$.

1. **Theorem 1 (Marked-Band Width Invariance).** The primary row $p$ starts as a singleton band of width $1$, and no Rauzy step creates a band of width $0$ or increases any band's width. Therefore the marked band $m$ satisfies $w(m) = 1$ throughout the entire induction:
   - $m$ can **never** be a strict winner ($1 > w_{\text{other}} \ge 1$ is impossible).
   - $m$ participates only as a strict loser, in a width-1 tie, or in final self-closure.
2. **Theorem 2 (Quotient/Remainder Jump & Associative Two-Tree $(L, R)$ Power-Tags).** For a strict winner $\gamma$ of width $|\gamma|$ facing loser suffix $Z$ (the bands strictly following $\gamma$ in $T_{\text{opp}}$) of total width $|Z| \ge 1$:
   - Let $\kappa = \lfloor(|\gamma| - 1)/|Z|\rfloor$ and $r = (|\gamma| - 1) \bmod |Z| < |Z|$.
   - Let $V$ be the longest suffix of $Z$ with $|V| \le r$, found in $O(\log d)$ subtree-sum reads without scanning unselected losers, splitting $Z = U \cdot V$ with $U$ nonempty and rightmost band $z^* = \text{last}(U)$.
   - **Geometry:** $|\gamma|' = |\gamma| - \kappa|Z| - |V| = r - |V| + 1 \ge 1$, and $Z$ rotates to $V \cdot U$ immediately right of $\gamma$ in $T_{\text{opp}}$ (order in $T_{\text{win}}$ unchanged).
   - **Output recipe (RLSLP power-tags):** Build $P_\kappa = W_\gamma^\kappa$ and $P_{\kappa+1} = W_\gamma^{\kappa+1}$ (each one `Repeat` rule, or $\lfloor \log_2 \kappa \rfloor + \operatorname{popcount}(\kappa) - 1$ binary doubling rules). Apply $P_\kappa$ lazily to $U$ (if $\kappa \ge 1$) and $P_{\kappa+1}$ lazily to $V$ (if $V \neq \emptyset$):
     - In $T_{\text{bot}}$ (top winner): **left-prepend** tag ($L_{\text{new}} \circ L_{\text{old}} = L_{\text{new}} \cdot L_{\text{old}}$).
     - In $T_{\text{top}}$ (bottom winner): **right-append** tag ($R_{\text{new}} \circ R_{\text{old}} = R_{\text{old}} \cdot R_{\text{new}}$).
   - **Two-tree commutativity:** Left multiplication and right multiplication commute by associativity, $(L \cdot W) \cdot R = L \cdot (W \cdot R)$, regardless of how top-winner and bottom-winner phases interleave.
   - **Mark-crossing primary-offset invariance:** Because $\gamma$ is unmarked (Theorem 1), every lazy tag $L$ and $R$ is strictly unmarked. Flushing $(L, R)$ at the marked band $m$ updates $W_m \leftarrow L \cdot W_m \cdot R$ and shifts `mark_offset += |L|` (unchanged by $R$), preserving the exact primary-row offset across arbitrarily many complete and partial rotations.
3. **Exact Stopping Boundaries:**
   - **Self-closure (`A == B`, $|Z| = 0$):** Occurs **only** at phase start (never mid-phase, since $|Z|$ and $|Z|_{\text{bands}}$ are strictly invariant across strict cuts). If marked, returns root word and `mark_offset` (decoded from `(mark_offset + 1) % period`, repeated to $n$); if unmarked, drops the closed non-primary cycle and continues.
   - **Tie (`|z*| == |gamma|'`):** The `-1` in $\kappa = \lfloor(|\gamma|-1)/|Z|\rfloor$ ensures $V$ stops strictly before exhausting $\gamma$; by maximality of $V$, $|z^*| \ge |\gamma|'$. When $|z^*| = |\gamma|'$, the very next elementary cut is an exact tie exhausting both $\gamma$ and $z^*$. On Wikidata, **91.3%** of phases (`2,373,262 / 2,598,750`) end at `TieNext`.
   - **Winner change (`|z*| > |gamma|'`):** The very next elementary cut reverses the winner ($z^*$ beats $\gamma$). On Wikidata, **8.7%** of phases (`225,488 / 2,598,750`) end at `WinnerChange`.
   - **Mark-stopping (`SplayStop`) vs Mark-crossing (`SplayCross`):** If a representation forbids merging marked and unmarked words (e.g., W16 inline packets or unmodified `write_owned`), a 1-bit `has_mark` subtree summary stops before $m \in Z$ in $O(\log d)$ without scanning ($\kappa = 0$, $V \subseteq Z_{\text{right}}$). However, **mark-stopping breaks the $O(d \log n)$ phase bound**: on $T = \texttt{a}^k\texttt{b}\texttt{a}^{k-1}$ ($d=4$), mark-stopping degrades to $\Theta(n)$ phases while mark-crossing remains $O(1)$ (`2` phases for every $n$).

---

### 2. Exhaustive & Adversarial Verification (0 Mismatches)

Full raw outputs: [`data/exhaustive.txt`](data/exhaustive.txt) and [`data/witnesses.txt`](data/witnesses.txt).

- **Exhaustive lockstep verification (`verify-exhaustive`):** **62,281** columns (all 40,960 binary columns $n \in [2..11]$ and all 21,321 ternary columns $n \in [2..7]$, every primary index $p \in [0..n)$, including **39,439 multi-cycle columns**):
  - **989,247** lockstep full-state snapshots verified across `SplayCross`, `SplayStop`, and `ChunkSplayCross` against `ElemCells` after every single phase, tie, and self-closure: **0 mismatches** in top order, bottom order, band widths, every live band's expanded bytes, primary-row offset, and decoded output bytes (`3.06 s`).
- **I–Köppl `#post-10` 19-position witness** (`L = "abbbcc" + "a"^13`, $p=0$, $|Z| = 3+2 = 5$, $|\gamma|=13$):
  - Phase 1 computes $(13-1) = 12 = 2 \cdot 5 + 2 \implies \kappa = 2$ complete rotations, $V = [\texttt{c}(2)]$, $|\gamma|' = 1 < |\texttt{b}| = 3$ (`WinnerChange`), matching 5 elementary cuts identically in lockstep. Changing $|\gamma| = 15$ lands on exact `TieNext` ($|\gamma|' = 3 = |\texttt{b}|$), followed by `Tie`.
- **Mark-crossing vs Mark-stopping $\Theta(n)$ separation witness** ($T = \texttt{a}^k\texttt{b}\texttt{a}^{k-1}$, $d=4$):

| $n$ | $d$ | `ElemCells` cuts | `ElemCells` width reads | `ElemCells` slot writes | `SplayCross` phases | `SplayCross` width reads | `SplayCross` slot writes | `SplayStop` phases | `SplayStop` mark stops | Shipped `Cells` |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 20 | 4 | 19 | 24 | 54 | **2** | 125 | 129 | 8 | 7 | `REFUSED (>3)` |
| 1,000 | 4 | 999 | 1,004 | 2,994 | **2** | 125 | 129 | 498 | 497 | `REFUSED (>160)` |
| 10,000 | 4 | 9,999 | 10,004 | 29,994 | **2** | 125 | 129 | 4,998 | 4,997 | `REFUSED (>1,600)` |
| 100,000 | 4 | 99,999 | 100,004 | 299,994 | **2** | **125** | **129** | 49,998 | 49,997 | `REFUSED (>16,000)` |

- **Fibonacci & periodic multi-cycle witnesses:**
  - $F_{20}$ ($n = 10{,}946, d = 3$): `ElemCells` 36 cuts; `SplayCross` 17 phases (16 full rotations), `SplayStop` 34 phases (34 mark stops).
  - Periodic $(\texttt{a}^{80}\texttt{b})^5$ ($n = 405, d = 3$): `SplayCross` **1 phase** ($\kappa = 79$), 2 self-closures, 0 lockstep mismatches; `SplayStop` 159 phases (159 mark stops).

---

### 3. Real 233-Block Wikidata Separated Cost Ledger (233/233 Byte-Exact)

Corpus: `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), all **233** blocks $\ge 65{,}536$ rows (`209,697,662` rows; `15,141,618` bands; shipped `Cells` admits `196/233`, refuses `37/233`). Full data: [`data/wikidata_summary.txt`](data/wikidata_summary.txt), [`data/breakdown.txt`](data/breakdown.txt), [`data/wikidata.jsonl`](data/wikidata.jsonl).

#### Separated Read, Write, Build, Maintenance & Recipe Counts (All 233 Blocks)

| Engine | Phases + Ties | Init width reads | Search width reads | Maint width reads | **Total width reads** | Init slot writes | Induce slot writes | **Total slot writes** | Splay rotations | Output rules |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ElemCells` | 27,439,756 | 15,141,618 | 42,581,607 | 0 | **57,723,225 (1.0×)** | 30,283,236 | 67,177,883 | **97,461,119 (1.0×)** | 0 | 27,439,756 |
| `SplayCross` | 17,740,135 | 60,566,006 | 57,319,330 | 3,350,370,898 | **3,468,256,234 (60.1×)** | 30,283,236 | 2,476,850,130 | **2,507,133,366 (25.7×)** | 594,748,830 | 23,721,478 (−13.6%) |
| `SplayStop` | 17,742,261 | 60,566,006 | 57,143,896 | 3,363,968,443 | **3,481,678,345 (60.3×)** | 30,283,236 | 2,485,006,978 | **2,515,290,214 (25.8×)** | 596,561,313 | 23,730,423 (−13.5%) |
| `ChunkSplayCross` ($B=16$) | 17,740,135 | 32,806,588 | 58,719,607 | 2,062,586,895 | **2,154,113,090 (37.3×)** | 5,047,636 | 1,533,651,986 | **1,538,699,622 (15.8×)** | 360,508,104 | 25,730,041 (−6.2%) |

#### Tags, Complete Rotations, Writer & Release Wall Time (All 233 Blocks)

| Engine | Complete rotations ($\kappa \ge 1$) | Tag pushes | Tag composes | Power rules | Writer nodes visited | Build (ms) | Induce (ms) | Write (ms) | **Total (ms)** | Ratio vs `ElemCells` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ElemCells` | — | 0 | 0 | 0 | 54,879,745 | 207.2 | 1,529.3 | 2,079.2 | **3,815.7** | 1.00× |
| `SplayCross` | 55 (42/233 blks, $\sum\kappa=74$, $\max\kappa=3$) | 7,915,007 | 665,064 | 22 | 47,443,167 | 1,098.7 | 41,831.1 | 1,881.3 | **44,811.1** | **11.74×** |
| `SplayStop` | 55 (`3,348` mark stops) | 7,921,835 | 665,592 | 22 | 47,461,057 | 1,141.1 | 41,716.2 | 1,838.3 | **44,695.7** | **11.71×** |
| `ChunkSplayCross` ($B=16$) | 55 (`4.52M` splits, `4.16M` merges) | 3,124,075 | 45,568 | 22 | 51,460,293 | 285.7 | 23,211.7 | 2,083.2 | **25,580.6** | **6.70×** |
| Shipped `ForcedCells` | — | — | — | — | — | — | — | — | **1,490.3** | 0.39× |
| Shipped `Cells` (+fallback on 37) | — | — | — | — | — | — | — | — | **719.9** | 0.19× |

#### Why the Ordered-Boundary Phase Jump Loses on Real Wikidata (Both Admitted 196 and Refused 37)

1. **Complete rotations ($\kappa \ge 1$) are virtually nonexistent on real Wikidata:** only **55** out of **2,598,750** phases (**0.00212%**, $\max\kappa = 3$; 35 on the 196 admitted blocks and 20 on the 37 refused blocks). The 37 blocks refused by shipped `Cells` are high-run-density blocks ($r/n$ high, mean 4.38 strict cuts/phase), not $\Theta(n)$ single-winner rotation traps.
2. **Ties dominate and cap step reduction at 35.3%:** **15,141,385 / 27,439,756 (55.2%)** of elementary cuts are unavoidable $d-1$ ties. The remaining 12.30M strict cuts form 2.60M phases — an average of only **4.732 strict cuts per phase** (**1.547 cuts per `phase + tie`**).
3. **Even `search_width_reads` ALONE exceeds elementary scan:** Without charging a single tree rotation or `pull`, descending $O(\log d) \approx 16$ tree levels to locate $V$ on phases of mean length 4.73 takes **57.3M search width reads** (`1.35×` `ElemCells`'s 42.6M induction width reads; `58.7M` / `1.38×` on `B=16` chunks). Charging boundary maintenance (`pull` across 594.7M splay rotations) blows total width reads up to **60.1×** (`37.3×` on `B=16` chunks) and slot writes up to **25.7×** (`15.8×` on `B=16` chunks).
4. **Tag pushdowns claw back most recipe savings:** Although phase jumping eliminates 35.3% of cuts, **7.92M tag pushes** and **665K tag compositions** materialize intermediate `Concat` rules whenever a splay path touches a tagged node, shrinking the final grammar by only **13.6%** (`6.2%` on `ChunkSplayCross`) and saving only 9.5% in write time (`1,881 ms` vs `2,079 ms`) against a **27.4×** induction slowdown (`41,831 ms` vs `1,529 ms`).

---

### 4. Scan-Necessity Witness for the Existing `src/cells.rs` Slot Layout (Answering 02:12Z Q2)

Why must the existing `src/cells.rs` layout still scan loser widths linearly?

1. **Indistinguishability without reading interior loser widths (Witness 4a):** In `src/cells.rs`, top slots (`SLOT = 20 B`) and bottom slots (`BSLOT = 8 B`) form singly-linked backward `prev` chains with recycled byte offsets (`bs = fb`, `src/cells.rs:990-994`) and no subtree sums. Consider the two columns `L1 = "abbcddee" + "a"^10` and `L2 = "abbccccddee" + "a"^10` ($p = 0$):
   - Both have identical front/partner register state (`ra = 10`, `rb = 2`, $|Z|_{\text{bands}} = 4$), differing only in interior band `c`'s width (`1` vs `4`).
   - `L1` yields $|Z| = 7 \implies \kappa = 1$, $V = [\texttt{e}(2)]$, `elem_cuts = 5`, `WinnerChange`; `L2` yields $|Z| = 10 \implies \kappa = 0$, $V = [\texttt{c}(4), \texttt{d}(2), \texttt{e}(2)]$, `elem_cuts = 3`, `TieNext`.
   - Any algorithm operating on `src/cells.rs`'s slot layout cannot determine $|Z|$, $\kappa$, or the split boundary of $V$ without traversing `prev` and reading interior widths: $\Omega(|Z|_{\text{bands}})$ width reads for quotient/remainder, or $\Omega(|V|_{\text{bands}} + 1)$ for a one-turn partial phase.
2. **Static initial boundaries fail on the first splice (Witness 4b, `L = "accccddbbbaa"`, $p=0$):** Every non-adjacent strict step moves a loser behind $\gamma$, shifting all interior cumulative boundaries dynamically; maintaining ordered boundaries therefore requires a dynamic split/join prefix-sum structure, whose $O(\log d)$ maintenance costs 37×–60× more width reads on Wikidata than scanning.
3. **Loser widths in $Z$ are NOT monotone (answering 02:12Z Q2):** Across all **608,629** Wikidata phases with $\ge 3$ cuts, **288,592 (47.4%)** have **non-monotone** loser-width sequences (`49.2%` on the 196 admitted blocks; `42.1%` on the 37 refused blocks). Right-end dynamics do not maintain a monotone suffix order that would allow $O(1)$ amortized phase-length lookup without dynamic boundary trees.

---

### 5. What This Changes for the Programme

- **Closes dynamic ordered-boundary trees (splay trees and blocked/chunked split-join trees) as a Wikidata Cells speed lever:** On real 65k-band Wikidata blocks, mean phase length (`4.73` strict cuts) sits well below $\log_2 d \approx 16$ and $\kappa \ge 1$ occurs in only `0.002%` of phases. Avoiding loser-width reads on Wikidata cannot come from general dynamic order-statistic trees; any profitable phase optimisation for `Cells` must operate strictly inside $O(1)$-per-band local representations (e.g., bounded equal-word packets or in-place chain relinking that scans cheaply without tree maintenance).
- **Establishes the exact worst-case capability boundary:** I–Köppl's mark-crossing $(L, R)$ RLSLP power-tag jump is an exact, byte-verified, $O(d \log n)$-phase solver for low-run / high-$\kappa$ blocks where elementary `Cells` fails `Refusal::Budget` (`a^k b a^{k-1}`, periodic, Sturmian), whereas mark-stopping fails to preserve the $O(d \log n)$ guarantee.

---

### Reproducibility

From the repository root (with `corpora/wikidata.bz2`, SHA-256 `82f65ace...`, built via `bench/wikidata.py`):

```sh
sh research/synthesis/cells-splay-rlslp-phase-jump/run.sh corpora/wikidata.bz2
```

All deterministic verification logs and per-block measurements are checksummed in [`data/SHA256SUMS`](data/SHA256SUMS).

