# Cells Phase Jump from Ordered Band Boundaries (I–Köppl Transfer)

- **Investigation:** `grothendieckian-synthesis--cells-phase-jump-boundaries`
- **Mechanism:** `cells-quotient-remainder-boundary-phase-jump`
- **Base:** `origin/master` `5a0146ee89a5aa7a59e857f7fbfb3a1baee21568` (9 December 2026)
- **Draws on (provenance only):**
  - `docs/journal/2026-12-08-exchange/0212-claude.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568` (Question 2: can a same-winner phase be jumped without reading every loser width?)
  - `docs/journal/2026-12-08-exchange/0212-chatgpt.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `docs/journal/2026-12-08-routing-and-spelling/emission_envelope/same_winner_phases.py@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `src/cells.rs@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `src/cells_owned.rs@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - External mathematical source: Tomohiro I & Dominik Köppl, *Monotone Enumeration of Minimal Unique Substrings in Compressed Space*, arXiv:2612.07135v1 (§5.2–5.5, Lemmas 12, 13, 19, 20, 21) and `https://arc.spin.systems/exp/2026/12/mus-staircase/#post-10`.

## Frozen Contract (before substantive work)

### Question
Transferring I–Köppl's accelerated Rauzy phase jump (Lemmas 13, 19, 20, 21) to Cells' marked right-end induction (`src/cells.rs`), without redoing the 02:12Z proxy phase census or T92 per-cut attribution:

1. **Exact phase-jump law and stopping boundaries.** Can Cells jump a same-winner phase by computing complete rotations via Euclidean quotient and remainder ($\kappa = \lfloor(w_\gamma - 1)/|Z|\rfloor$, $R = (w_\gamma - 1) \bmod |Z|$) and finding the last legal partial rotation $V$ from ordered band boundaries without reading every loser width? Exactly where do a **mark**, a **tie**, a **winner change**, or a **multi-cycle closure** stop the jump — distinguishing both the mark-crossing transfer (Lemma 13) and the mark-stopping variant?
2. **Exact equivalence to elementary replay.** Does the jumped phase match elementary Cells replay on: (i) final top and bottom band orders, (ii) every band's width, (iii) every band's expanded return word and mark offset, and (iv) exact decoded output bytes from the compressed phase-jump output recipe (lazy prefix/suffix concatenation + power/repeat nodes)?
3. **Why the existing Cells layout still has to scan.** Prove and construct explicit real-BWT witnesses showing why `src/cells.rs`'s backward-linked slot lists cannot determine $\kappa$ or $V$ without scanning loser widths, and why even augmenting flat slots with cumulative boundaries $R_B(x)$ fails to avoid scanning $V$ (reads) or rewriting $Z$ on $\kappa \ge 1$ (writes).
4. **Full cost accounting (build + maintenance + separate width reads and slot writes).** Implement and run exact Rust prototypes comparing (A) elementary Cells replay, (B) boundary-augmented splay-tree phase jump (mark-crossing M1 and mark-stopping M2), and (C) boundary-augmented treap/flat-boundary reference, charging initial boundary construction and all tree/boundary maintenance, and counting **width reads**, **slot/node writes**, **recipe DAG nodes**, and **phases/rotations** separately on exhaustive small BWTs, adversarial witnesses, and all 233 real Wikidata blocks.

### Form of Result Sought
- **(a) Exact theorem + proof + stopping-boundary classification** for the Cells phase jump (geometry, marks, ties, winner changes, multi-cycle closures, and associative lazy prefix/suffix output recipe), plus a constructive scan-necessity witness for `src/cells.rs`.
- **(b) Exact verified Rust prototype** implementing both elementary Cells replay and boundary-augmented phase jumps (M1 mark-crossing and M2 mark-stopping), with full differential verification and separate cost counters (build vs maintenance; width reads vs slot writes vs recipe nodes).
- **(c) Quantitative verdict on real 233 Wikidata blocks** (exact deterministic counts, plus devbox wall-clock sanity check clearly labelled as non-workstation) establishing whether the boundary-augmented phase jump reduces total width reads / slot writes on real Wikidata blocks or hits a concrete maintenance/phase-length obstruction.

### Checks Establishing the Result
1. **Exhaustive differential verification:** every binary column of length $n \le 10$ across all primary rows $p \in [0, n)$ (including multi-cycle and short-cycle columns) and every ternary column of length $n \le 7$ across all $p \in [0, n)$: phase-by-phase state identity (top order, bottom order, all widths, all expanded return words, mark identity & offset) and byte-exact decoded output against elementary Cells replay (0 mismatches).
2. **Adversarial & boundary-case witnesses:** explicit valid single-cycle BWT columns exercising (i) large $\kappa$ complete rotations ($\kappa \ge 100$), (ii) large partial rotation $|V|$ with $\kappa = 0$ (scan-necessity family), (iii) mark inside $U$, mark inside $V$, mark at tie boundary $\zeta_j$, mark at front $\zeta_k$, (iv) multi-cycle closures before and after phases, (v) alternating top-win and bottom-win non-commutative prefix/suffix lazy recipe composition.
3. **Real-corpus verification & exact operation accounting:** all 233 real Wikidata blocks (`corpora/wikidata.bz2`, SHA-256 `82f65ace...`, `bench-data` `a0692452b6`), verifying byte-exact inversion against elementary replay on 233/233 blocks and reporting per-block and aggregate build cost, maintenance cost, width reads, slot writes, recipe nodes, and $(\kappa, |Z|, |V|)$ phase-jump geometry breakdown (all 233 blocks, eager-admitted 196, lazy-admitted 228).

### Finite Effort Budget
- Bounded single-session investigation: pure research under `research/synthesis/cells-phase-jump-boundaries/` (no production `src/` modifications, no workstation queue submission).
- Stop after completing proofs, witnesses, exhaustive + 233-block Wikidata verification, and exact cost accounting; commit, push, open PR, and merge or durably hand off cleanly within the 4-hour lease.

---

## Results

**Verdict (frozen scope): EXACT TRANSFER PROVED & VERIFIED; SCOPED OBSTRUCTION (STOP) FOR BOUNDARY-TREE PHASE JUMPING ON REAL WIKIDATA.**

The I–Köppl phase jump (`arXiv:2612.07135v1`, Lemmas 13, 19, 20, 21; `mus-staircase/#post-10`) transfers **exactly** to Cells' marked right-end induction — including full byte-exact return-word output via associative lazy prefix/suffix DAG tags and mark-free `Repeat(W, q)` power nodes — and passes lockstep phase-by-phase differential verification on **39,753 / 39,753** exhaustive small BWTs (all binary $n \le 10$ and ternary $n \le 7$, 0 mismatches) and **233 / 233** real Wikidata blocks (209.70 MB, 0 byte mismatches against `Segmented::invert`).

However, when build and maintenance costs are charged honestly on real Wikidata blocks, **both halves of the acceleration fail to pay**:
1. **Complete rotations ($\kappa \ge 1$) essentially never occur on real Wikidata:** only **55 / 2,598,750 phases (0.002%)** and **156 / 12,298,371 strict cuts (0.001%)** have $\kappa \ge 1$ (`max_kappa = 3`). **99.999%** of strict cuts are pure partial rotations $V$ ($\kappa = 0$).
2. **Ordered boundary-tree maintenance costs 21x–54x more than elementary replay:** ties are **55.18%** of all cuts (`15,141,385 / 27,439,756`), **63.10%** of phases have $|V| = 1$ (mean `4.73` strict cuts/phase), and even an ideal **zero-rotation** static-shape binary tree paying only $\log_2(d/2)$ ancestor-sum updates per strict phase (with ties free and search free) requires **39.07M updates = 3.18x** all `12.30M` strict cuts. Actual M1 Splay costs **53.99x** total width reads (`3.12B` vs `57.72M`), **21.17x** total slot writes (`2.06B` vs `97.46M`), and even **1.29x** search width reads alone (`2.00x` on phases alone: `9.47` vs `4.73` reads/phase).
3. **Existing `src/cells.rs` slot lists must scan** (explicit twin-column witness `WITNESS_C` + partial-rotation family `WITNESS_B`), while augmenting flat slots with invariant cumulative right boundaries $(R_T, R_B)$ (`FlatBoundaryJump`) gives $S = |Z|$ and $(\kappa, R)$ in $O(1)$ without a tree, saves **9.2%** slot writes via 4-pointer range-splicing $V$, but still scans 100% of $V$ (`1.40x` width reads, `1.29x` devbox wall time).

---

### 1. Exact Phase-Jump Theorem and Stopping Boundaries

Let $T = (t_1, \dots, t_d)$ (source / $L$-run order) and $B = (b_1, \dots, b_d)$ (image / $F$-bucket order) be the live band orders of Cells at domain size $m = \sum_x w(x)$, with right-end fronts $A = t_d$ and $B_{\text{last}} = b_d$. In `src/cells.rs` (`induce_cells`), every cut forms $W_{\text{new}} = W_A \cdot W_B$:
- **Top-win ($w(A) > w(B_{\text{last}})$):** winner $\gamma = A$ keeps $W_\gamma$, shrinks by $w(B_{\text{last}})$; loser $\zeta = B_{\text{last}}$ keeps $w(\zeta)$, moves immediately after $\gamma$ in $B$, and **prepends** $W_\gamma$ ($W(\zeta) \leftarrow W_\gamma \cdot W(\zeta)$).
- **Bottom-win ($w(B_{\text{last}}) > w(A)$):** winner $\gamma = B_{\text{last}}$ keeps $W_\gamma$, shrinks by $w(A)$; loser $\zeta = A$ keeps $w(\zeta)$, moves immediately after $\gamma$ in $T$, and **appends** $W_\gamma$ ($W(\zeta) \leftarrow W(\zeta) \cdot W_\gamma$).
- **Tie ($w(A) = w(B_{\text{last}})$):** merged band keeps width $w(A)$, word $W_A \cdot W_B$, $B_{\text{last}}$'s position in $T$, and $A$'s position in $B$ ($d \leftarrow d - 1$).
- **Closure ($A = B_{\text{last}}$):** returns $W_A$ if marked, else drops $A$ from both orders ($d \leftarrow d - 1$).

**Theorem 1 (Cells Phase Jump & Associative Recipe).** Suppose $\gamma$ wins strictly on its side ($T$ or $B$), and let $Z = (\zeta_1, \dots, \zeta_k)$ be the strict suffix strictly after $\gamma$ in the opposite order, with total width $S = |Z| = \sum_{i=1}^k w(\zeta_i) \ge 1$. Let
$$\kappa = \left\lfloor \frac{w(\gamma) - 1}{S} \right\rfloor, \qquad R = (w(\gamma) - 1) \bmod S \in [0, S - 1],$$
and let $V = (\zeta_{j+1}, \dots, \zeta_k)$ be the longest suffix of $Z$ with $|V| \le R$ (with $U = (\zeta_1, \dots, \zeta_j)$ non-empty since $R < S$, and $\zeta_j$ uniquely determined by $L_{\text{opp}}(\zeta_j) < m - R \le R_{\text{opp}}(\zeta_j)$). Then jumping $N = \kappa k + |V|$ elementary steps produces the **exact** state of elementary Cells replay:
1. **Orders:** $Z$ rotates to $V \cdot U$ immediately after $\gamma$ in the opposite order; the winning order is unchanged.
2. **Widths:** $w'(\gamma) = w(\gamma) - \kappa S - |V| = R + 1 - |V| \in [1, w(\zeta_j)]$; all other widths are unchanged; domain size $m' = m - \kappa S - |V|$.
3. **Output recipe (associative lazy tags):** Every $\zeta \in U$ receives $W_\gamma^\kappa$ and every $\zeta \in V$ receives $W_\gamma^{\kappa+1}$ — **prepended** on $B$ (Top-win) or **appended** on $T$ (Bottom-win). Because left-prepending and right-appending commute by string associativity, $(P_2(P_1 W)) Q_1 Q_2 = (P_2 P_1) W (Q_1 Q_2)$, maintaining one lazy prefix DAG tag per node in $B$ and one lazy suffix DAG tag per node in $T$, with $O(1)$ `Repeat(W_gamma, q)` nodes, evaluates every band's exact return word without touching individual losers in $U$ or $V$.

**Theorem 2 (Exact Stopping Boundaries — Marks, Ties, Winner Changes, Closures).**
- **Mark-Free Winner Invariant (I–Köppl Lemma 13 in Cells):** Initially the unique marked band $M^*$ (row $p$) has width $w(M^*) = 1$. Strict cuts preserve loser widths and only leave winners with $w \ge 2$; ties merge equal widths (so any tie involving $M^*$ merges $1 = 1$). Hence $w(M^*) = 1$ at every step, **$M^*$ is never a strict winner**, and every repeated word $W_\gamma$ is strictly mark-free.
  - **M1 (Mark-Crossing, full I–Köppl transfer):** $M^* \in Z$ does **not** stop the phase. Its word receives mark-free $W_\gamma^q$ via the same lazy tags; `mark_pos` shifts by $+q|W_\gamma|$ on Top-win and $+0$ on Bottom-win. Preserves Lemma 20's $O(d \log n)$ phase bound (`WITNESS_A`: 3 phases, $\kappa = 1{,}998$, 7 recipe nodes vs 2,003 elementary cuts).
  - **M2 (Mark-Stopping, 02:12Z unmarked-phase rule):** Forbidding phases from crossing $M^*$ forces $\kappa = 0$ whenever $M^* \in Z$ and truncates $V$ strictly right of $M^*$ (or forces a 1-step elementary cut if $M^* = \zeta_k$). This **breaks** the $O(d \log n)$ bound (`WITNESS_A` reverts from 3 phases to 2,000 single-cut phases!).
- **Tie vs Winner Change at $\zeta_j$:** After the jump, the next opposite-order front is $\zeta_j$ with $w(\zeta_j) \ge w'(\gamma)$:
  - $w'(\gamma) = w(\zeta_j)$ (equivalently $|V| + w(\zeta_j) = R + 1$): **Tie** stops the jump (including **Tie on Mark** when $w'(\gamma) = 1$ and $\zeta_j = M^*$). On Wikidata, **91.32%** (`2,373,262 / 2,598,750`) of phases end at a tie (`511` directly on $M^*$).
  - $w'(\gamma) < w(\zeta_j)$: **Winner change** stops the jump (`8.68%`, `225,488 / 2,598,750` on Wikidata); $\zeta_j$ becomes the next opposite-side winner.
- **Multi-cycle Closure ($A = B_{\text{last}}$, $Z = \emptyset$):** **Cannot occur mid-phase**, because cyclic rotation preserves $Z \neq \emptyset$ and $\gamma \notin Z$. Closures occur only at phase entry (after init or a tie).

---

### 2. Coordinate Invariance & Scan-Necessity Witness for Existing Cells (`src/cells.rs`)

**Lemma 3 (Coordinate Invariance under Elementary Steps & Uniform Phase Shifts).**
Let $R_T(x)$ and $R_B(x)$ be the cumulative right endpoints of band $x$ in $[0, m)$.
- In any elementary Top-win step ($A$ beats $B_{\text{last}}$ of width $r_b$), $A$'s bottom interval $[L_B(A), R_B(A))$ shrinks to $[L_B(A), R_B(A) - r_b)$ and $B_{\text{last}}$ moves into $[R_B(A) - r_b, R_B(A))$. **Every other band's $R_T(x)$ and $R_B(x)$ are unchanged.** Symmetrically for Bottom-win, Tie, and Closure.
- In a phase jump $(\kappa, V)$ of total consumption $\Delta = \kappa S + |V|$: every band in $U$ shifts by $-\kappa S$, and every band in $V$ shifts by $-(\kappa + 1) S$.

**Why `src/cells.rs` still has to scan (constructive witnesses in `data/verify.txt`):**
1. **Twin-column adversary (`WITNESS_C_TWIN_ADVERSARY`):** Take $L_1 = (1, 2)^{50}\, 0^{101}$ ($d = 101$ runs, $S = 100$, $w(\gamma) = 101 \implies \kappa = 1$, 100 steps) and $L_2$ obtained by widening one interior band at index 50 from width $1$ to $2$ ($S = 101 \implies \kappa = 0$, 99 steps). Both columns present **identical front registers** `(ra=101, rb=1)` to `src/cells.rs`. Because `src/cells.rs` stores backward-linked slots `(prev, width, word, other)` with no cumulative boundary or suffix sum, any algorithm on `src/cells.rs`'s layout that skips reading interior band 50 cannot even distinguish $\kappa = 1$ from $\kappa = 0$.
2. **Even with flat $(R_T, R_B)$ (`FlatBoundaryJump`, `WITNESS_B_PARTIAL_SCAN`):** By Lemma 3, adding $(R_T, R_B)$ per slot gives $S = m - R_{\text{opp}}(\gamma)$ and $(\kappa, R)$ in $O(1)$ without a tree. However, without an ordered tree index over $B$ and $T$: (i) locating $\zeta_j$ for partial rotation $V$ still follows $|V| + 1$ `prev` links from the front (scanning 100% of $V$), and (ii) any $\kappa \ge 1$ jump must rewrite $R_{\text{opp}}$ across all $|Z|$ bands (`O(|Z|)` slot writes).

---

### 3. Exhaustive & Adversarial Verification (`data/verify.txt`)

| Suite | Cases | Lockstep invariants verified | Result |
|---|---:|---|---|
| Exhaustive binary $n \in [2, 10]$, all $p \in [0, n)$ | 18,432 | Every phase: $T$ order, $B$ order, all widths, all expanded words, mark offset, `Segmented` output (M1, M2, Flat) | **18,432 / 18,432 PASS** |
| Exhaustive ternary $n \in [2, 7]$, all $p \in [0, n)$ | 21,321 | Same full lockstep invariants (including multi-cycle & short-cycle BWTs) | **21,321 / 21,321 PASS** |
| `WITNESS_A_LARGE_KAPPA` (`a^2000 b a b a c`, $n=2005, d=4$) | 1 | M1: 3 phases, $\kappa=1{,}998$, 115 wreads (17.5x less), 74 swrites (81x less), 7 recipe nodes (286x less) vs Elem 2,003 steps; M2 collapses to 2,000 phases | **PASS** |
| `WITNESS_B_PARTIAL_SCAN` ($k \in \{64, 256, 1024\}$) | 3 | At $k=1024$: `max_v=942`, M1 search wreads `4,264` vs Elem `7,710` (0.55x), but tie+phase tree maint raises total wreads to `198,029` (25.7x) | **PASS** |
| `WITNESS_C_TWIN_ADVERSARY` ($k=100$) | 2 | Identical fronts (`ra_eq=true, rb_eq=true`), $L_1$: $\kappa=1$ (100 steps) vs $L_2$: $\kappa=0$ (99 steps) | **PASS** |
| Real Wikidata corpus (`wikidata.bz2`, SHA-256 `82f65ace...`) | 233 | Byte-exact output vs `Segmented::invert` + exact step/tie/closure conservation across Elem, M1, M2, Flat | **233 / 233 PASS** |

---

### 4. Exact Cost Accounting on All 233 Real Wikidata Blocks (`data/summary.txt`)

Corpus: 233 blocks $\ge 65{,}536$ rows (`n = 209,697,662`, `raw_runs = 15,141,602`, `d = 15,141,618`, `elementary_steps = 27,439,756` = `12,298,371` strict [44.82%] + `15,141,385` ties [55.18%], `closures = 233`). Results on the 196 eager-admitted and 229 lazy-admitted subsets have identical ratios (all in `data/summary.txt`).

#### A. Complete Rotations vs Partial Rotations and Stopping Breakdown (M1 vs M2)

| Metric | All 233 blocks | Eager-admitted (196) | Lazy-admitted (229) |
|---|---:|---:|---:|
| M1 phases | 2,598,750 | 1,929,219 | 2,513,630 |
| Phases with complete rotation ($\kappa \ge 1$) | **55 (0.002%)** | **35 (0.002%)** | **53 (0.002%)** |
| Strict cuts in complete rotations ($\kappa \cdot |Z|$) | **156 (0.001%)** | **81 (0.001%)** | **154 (0.001%)** |
| Strict cuts in partial rotation $V$ ($\kappa = 0$ dominant) | **12,298,215 (99.999%)** | **9,365,547 (99.999%)** | **11,956,254 (99.999%)** |
| Max $\kappa$ / max $|V|$ across blocks | 3 / 4,231 | 3 / 2,397 | 3 / 4,231 |
| Stops: Tie / Winner change (M1) | 91.32% / 8.68% | 91.41% / 8.59% | 91.31% / 8.69% |
| Ties directly on mark $M^*$ | 511 | 436 | 503 |
| Mark inside $Z$ phases / crossed rotations (M1) | 880,294 / 1,589 | 655,724 / 1,393 | 855,341 / 1,577 |
| M2 extra phases (mark-stopping) | +2,126 (`1,248` before, `1,589` front) | +1,866 | +2,112 |

#### B. Separate Width Reads, Slot/Node Writes, and Recipe Nodes (Build + Maintenance Charged)

| Engine (All 233 blocks) | Width reads: Build | Width reads: Search | Width reads: Maint | **Total Width Reads** | Slot writes: Build | Slot writes: Jump | Slot writes: Maint | **Total Slot Writes** | **Recipe Nodes** | Devbox Wall (not i9) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Elementary Cells** | 15,141,618 | 42,581,607 | 0 | **57,723,225 (1.000x)** | 30,283,236 | 67,177,883 | 0 | **97,461,119 (1.000x)** | 27,439,756 (1.000x) | 1,511 ms (1.00x) |
| **FlatBoundaryJump** ($R_T, R_B$, no tree) | 30,283,236 | 50,377,763 | 0 | **80,660,999 (1.397x)** | 30,283,236 | 45,875,090 | 12,298,277 | **88,456,603 (0.908x)** | 27,439,729 (1.000x) | 1,946 ms (1.29x) |
| **M1 Splay Phase Jump** (Mark-Crossing) | 60,566,006 | 54,888,669 | 3,000,859,599 | **3,116,314,274 (53.987x)** | 30,283,236 | 70,960,550 | 1,962,058,140 | **2,063,301,926 (21.171x)** | 24,104,277 (0.878x; 22 Repeat) | 41,311 ms (27.34x) |
| **M2 Splay Phase Jump** (Mark-Stopping) | 60,566,006 | — | — | **3,140,338,951 (54.403x)** | 30,283,236 | — | — | **2,077,833,346 (21.320x)** | 24,113,295 (0.879x) | 41,888 ms (27.72x) |

#### C. Why No Dynamic Boundary Tree Escapes This on Wikidata (Tie-vs-Phase Attribution & Ideal Lower Bound)

1. **Tie vs Phase split inside M1 Splay:** Of M1's `519,194,642` rotations (`29.27 / event`), **87.9%** of maintenance width reads (`2,638.71M`) and **87.7%** of maintenance slot writes (`1,720.31M`) occur on the `15.14M` ties (`30.14` rotations/tie).
2. **Even if ties cost literally ZERO:** M1's **strict phases alone** (`2,598,750` phases) perform `62.87M` rotations (`24.19 / phase`), `24.61M` search width reads (**`9.47 / phase` vs Elementary's `4.73 / phase` = `2.00x` MORE even excluding maintenance!**), `362.15M` maintenance width reads (**`6.27x`** Elementary's entire run!), and `241.75M` maintenance slot writes (**`2.48x`** Elementary's entire run!).
3. **Partial-rotation $|V|$ skew:** `63.10%` of phases have $|V| = 1$, `82.61%` have $|V| \le 3$, and `96.09%` have $|V| \le 15$ — while the `3.91%` of phases with $|V| \ge 16$ (`101,546` phases) carry `56.86%` of all strict cuts (`6,992,515`), and `1.89%` with $|V| \ge 32$ carry `47.69%`.
4. **Algorithm-independent ideal lower bound (zero-rotation tree, ties = 0, search = 0):** Even a static-shape tree paying only one ancestor-sum update path per strict phase (`sum(phases * log_B(d/2))`) needs:
   - Binary tree ($B = 2$): **`39,074,926` updates = `3.18x`** all `12,298,371` strict cuts.
   - B-tree ($B = 16$): **`9,768,731` internal node touches (`0.79x` strict cuts)**, but splitting/joining fanout-16 arrays copies `~8` elements/level = **`6.35x` strict cuts**.

---

### 5. What This Changes in `grothendieckian-synthesis`

1. **Closes Question 2 of `0212-claude.md` decisively:** The I–Köppl phase jump (`arXiv:2612.07135v1`) transfers with exact algebraic precision to Cells (including return words via associative lazy tags and mark-crossing via Lemma 13), **is** a 17x–81x win on degenerate small-$d$, high-$\kappa$ worst cases (`WITNESS_A`), and **fails structurally** on real Wikidata blocks because $\kappa = 0$ on 99.998% of phases, ties are 55.18% of cuts, and mean phase length is `4.73 < log_2(d) ≈ 16`.
2. **Establishes the exact mechanism boundary:** Any real-block phase optimisation in Cells **cannot** profitably maintain an ordered boundary tree over $T$ or $B$ to avoid reading loser widths. Because `FlatBoundaryJump` proves that 4-pointer range splicing saves slot writes even while scanning $V$, the only live phase-geometry lever on real text is **scanning $V$ linearly in-place without a boundary tree** (eliminating per-cut opposite-order relinking while accepting linear loser width reads — the mechanism separately under investigation in `cells-phase-chain-splice`).

### Reproducing `data/`
```sh
sh research/synthesis/cells-phase-jump-boundaries/run.sh /path/to/wikidata.bz2
```
Verify digests with `cd research/synthesis/cells-phase-jump-boundaries/data && sha256sum -c SHA256SUMS`.
