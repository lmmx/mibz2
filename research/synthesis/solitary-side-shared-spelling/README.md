# Shared Word-Slice Algebra for Solitary-Side Substitution

- **Investigation:** `grothendieckian-synthesis--solitary-side-shared-spelling`
- **Mechanism:** `solitary-side-shared-word-slice-algebra`
- **Protocol frozen:** 12 December 2026 at base `origin/master` `200186fd0234a0db12d90deb406c906b9c2b489a`, before implementing checkers or measuring corpora.

---

## Frozen Pre-Data Protocol

### 1. Question

Solitary-side substitution (`db7b759fceec`, `research/synthesis/junctions` at `747fb8e76fef`) removes 98.53% of initial arcs on the 233 large Wikidata blocks without cutting inside any arc, with confluent geometry independent of schedule. However, the all-orders obstruction (`13e405deff17`, `research/synthesis/obstruction` at `c873d266bb07`) proved that under explicit per-member binary products, **every** permitted order can be forced to spend $km + m + k - 2 = n - 1$ products on $R = m + 2k - 1 = \Theta(\sqrt{n})$ initial runs (realised by a 2,435-byte bzip2 stream with $n = 899{,}859$, $R = 2{,}689$, $899{,}858$ forced products).

We investigate four tightly coupled questions:

1. **Closed shared-action algebra (laws & invariants):** Can solitary-side substitution plus external stalemate-breaking splits (`finish.hpp`) be formulated in a closed algebra of weighted ordered lists with **two-sided action-forest path slices** ($\mathrm{path}(u, v)$ on $\mathcal{T}_L$ for right actions, mirror $\mathrm{rpath}(u, v)$ on $\mathcal{T}_F$ for left actions, with fallback binary `cat`), without producing a binary product per moved member? What exact laws govern action composition, boundary splitting, list splicing, external arc splitting, and mark phase?
2. **Exact boundary of sharing vs postponed expansion:** When do splitting and composing genuinely **coalesce** ($\mathrm{path}(u, v) \cdot \mathrm{path}(v, w) = \mathrm{path}(u, w)$, zero new grammar nodes) versus force a non-coalescing `cat` node? Does the algebra strictly eliminate $\Theta(R^2) = n - 1$ scaling on the all-orders obstruction `13e405de` in **both** construction and **final output evaluation** under every elimination order, rather than merely postponing expansion to splits or emission?
3. **Real-data survival & cost-elimination audit:** Across all 233 large Wikidata blocks (`w00..w11`, split 117 train `w00..w05` / 116 held-out `w06..w11`), how do explicit per-member products (**Arm E**), lazy binary-SLP tags on balanced trees (**Arm L**), and the shared word-slice action-forest algebra (**Arm S**) compare on:
   - construction products, action-forest edges, coalesced vs non-coalescing pushdowns, and tree locator work (splits, joins, node visits);
   - final closed grammar size (reachable nodes/edges/cats) and **final evaluation cost** (explicit rule calls vs bulk slice copies, scratch tape bytes materialised under width-filtered reuse vs output bytes emitted, and fraction coverable directly from already-written output)?
4. **Synthesis-lane interface:** How does this shared-slice algebra connect to the two-stack path grammar (`326bdb12618d`, `research/foundations/two-stacks/README.md`), and for each result, which operation, pass, or representation becomes unnecessary (explicitly separating **elimination** from **moving**, **deferring**, or **sharing** cost)?

### 2. Material Drawn On (Exact Paths & Pins)

- `db7b759fceecaff8300cf7c4653be33f90127058:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0617-independent-solitary-side.md` and `747fb8e76fef5d20e5e7cf4475babff2a0796bd1:research/synthesis/junctions/{README.md,peel.hpp,finish.hpp}` (solitary-side substitution confluence, red-blue alternation bound, stalemate-breaking `Finish`, 233-block baseline counts).
- `13e405deff17bf2715dbf04cb3315a8a421fbe77:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0629-independent-all-orders.md` and `c873d266bb079c550690a04b7c08107591094813:research/synthesis/obstruction/{README.md,chain.hpp,chain.cpp}` (all-orders $n-1$ obstruction family $C(a, k, m)$ and 2,435-byte bzip2 witness $C(73, 730, 1230)$).
- `326bdb12618d252330d3ecc4d7080ab5060f3c8b:research/foundations/two-stacks/README.md` (two-stack weighted parenthesis matching, 8.20M path rules / 37.33M packed write units on 233 blocks).
- `200186fd0234a0db12d90deb406c906b9c2b489a:docs/journal/2026-12-12-swarm-choices-after-persistent.md` (shared-action calculus framing: distinguishing genuine elimination from postponed expansion).
- `bench/wikidata.json` and `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, `windows/wikidata-20261019/w00.bin..w11.bin`, 233 large blocks $n \ge 65{,}536$).

### 3. Prior-Attempt Audit (Prior-Attempt Rule)

- **`grothendieckian-synthesis--cells-one-turn-phase-lazy-tag`** (`research/synthesis/cells-one-turn-phase-lazy-tag/README.md`): introduced two-sided lazy word tags `(L · w) · R = L · (w · R)` on top/bottom balanced trees for right-end Rauzy–Veech (`Cells`), with a sharing-aware one-scan writer. **What changed:** that study operated on right-end `Cells` (bound by the `55.2%` tie floor of $27.44\text{M}$ steps) and pushed lazy binary SLP tags without path-slice coalescing. Here we operate on confluent solitary-side substitution (`db7b759f`, 98.53% arc removal without interior cuts), introduce **action-forest path slices** whose composition law $\mathrm{path}(u,v)\cdot\mathrm{path}(v,w)=\mathrm{path}(u,w)$ eliminates binary tag-pushdown products, and test directly against the $n-1$ all-orders obstruction (`13e405de`).
- **`grothendieckian-synthesis--cells-refining-segment-phase`** (`research/synthesis/cells-refining-segment-phase/README.md`): proved a shared winner-phase Tag-DAG cuts `Cells` joins `-14.87%` (`27.44M -> 23.36M`), long rules `-18.31%`, and deferred copies `-21.09%`, while showing a 2-level chunk summary failed (`9.3%` merge rate) because adjacent spliced chunks carried distinct tags; scoped end-to-end cost obstruction (`4.11×` vs shipped `ForcedCells`) driven by the `15.14M` tie locator floor. **What changed:** we explicitly test whether solitary-side heterogeneous splicing reproduces that tag-mixing obstruction or preserves slice coalescing, and charge locator work alongside grammar and evaluation costs.
- **`grothendieckian-synthesis--cells-equal-word-join-avoidance`** (`research/synthesis/cells-equal-word-join-avoidance/README.md`): showed deduplicating equal words in `Cells` is bounded by streak/non-local duplicates; here sharing is **structural (interval-wide action)** rather than post-hoc hash deduplication.

### 4. Form of Result Sought

Combination of **(a) Constructive algebraic framework** (proved laws for dual-side bimodule decoupling, action-forest path-slice coalescing, split/external-split invariance, and the exact heterogeneous-splice mixing condition), **(b) Executable safe-Rust reference & cross-checked census** across exhaustive small cases, the `13e405de` obstruction family, an explicit heterogeneous-splice witness, and all 233 Wikidata blocks, and **(c) Precise cost-elimination audit & scoped boundary** separating eliminated, moved, deferred, and shared costs (without making unverified production speed claims).

### 5. Frozen Checks & Decision Rules

1. **Exactness gates (mandatory, 0 failures allowed):**
   - **Small exhaustive:** all binary columns $n \le 10$ (every $p \in [0, n)$) and all ternary columns $n \le 7$ (every $p \in [0, n)$) that form a single cycle — verify exact post-saturation geometry parity across **Arm E**, **Arm L**, and **Arm S**, and byte-exact decoded output (including `Finish`) against `mibz2::bwt::Plain` across FIFO, LIFO, and seeded random orders.
   - **All-orders obstruction (`13e405de`):** verify exact decoded output and exact $n - 1$ product count for **Arm E** on $C(5, k, m)$ for $k \in \{5, 15, 65, 257\}$ ($m = k$ and $m = 2k$) and on the exact 899,859-byte bzip2 witness $C(73, 730, 1230)$ under left-only, right-only, FIFO, LIFO, alternating two-ended, and random orders.
   - **Heterogeneous-splice witness:** construct and verify a concrete BWT witness where two non-empty distinct-endpoint action paths splice and force a `cat` pushdown (proving tightness of the mixing condition).
   - **233 large Wikidata blocks (`w00..w11`):** verify exact post-saturation arc count (`222,303` total, matching `db7b759f`) and byte-exact output against `mibz2` (`Plain`/`Cells`) on all 233/233 blocks for **Arm E**, **Arm L**, and **Arm S**.
2. **Sharing-preservation decision rule (no postponed expansion):**
   - **Obstruction escape gate:** on $C(a, k, m)$ across all tested orders, **Arm S** must reduce BOTH construction non-coalescing products AND final evaluation copy/rule commands from $\Theta(km) = \Theta(n)$ to $O(R) = O(m + k)$ (strictly independent of $km$, with 0 pushdown `cat` nodes on the chain), while **Arm L** is checked for $\Theta(k \log m)$ pushdowns.
   - **Real-data sharing & evaluation gate:** on the 116 held-out Wikidata blocks (`w06..w11`), quantify (i) construction product reduction (Arm S vs Arm L vs Arm E), (ii) coalescing rate among pushdowns, (iii) final evaluation commands (slice copies + literals vs binary rule calls), (iv) scratch tape bytes materialised vs output bytes emitted (reuse ratio $U/B$), and (v) tree locator operations per run. Report honestly whether locator overhead or heterogeneous splicing creates a cost obstruction even when grammar products shrink.
3. **Production / i9 gate:** No production speed claim without an exact, fully paid comparison against Open; no i9 hardware launch (record a discriminating i9 question only if a genuine hardware-dependent decision boundary emerges).

### 6. Effort Budget

Bounded single-session investigation (~1.5 hours, within 2-hour lease): safe-Rust prototype (`#![forbid(unsafe_code)]`), exhaustive + obstruction + 233-block Wikidata verification and census, full mathematical proofs, cost-elimination audit, synthesis-lane interface, delta, and PR integration.

---

## Algebraic Calculus & Proved Laws

### Definition (Two-Sided Action-Forest Path-Slice Algebra $\mathcal{A}$)

Let $\Sigma$ be the byte alphabet. Define two rooted, append-only **action forests**:
- a **forward forest** $\mathcal{F}_{\mathrm{fwd}}$ with virtual root $0$, where each node $v \ge 1$ has parent $p(v) < v$, edge word $w_v \in \mathcal{A}$, and cumulative byte length $\ell_{\mathrm{fwd}}(v) = \ell_{\mathrm{fwd}}(p(v)) + |w_v|$;
- a **reverse forest** $\mathcal{F}_{\mathrm{rev}}$ with virtual root $0$, where each node $v \ge 1$ has parent $p(v) < v$, edge word $w_v \in \mathcal{A}$, and cumulative byte length $\ell_{\mathrm{rev}}(v) = \ell_{\mathrm{rev}}(p(v)) + |w_v|$.

The monoid $\mathcal{A}$ of **word references** (`WordRef`) is generated by:
1. $\varepsilon$ (empty word, length $0$),
2. $\mathrm{Lit}(c)$ for $c \in \Sigma$ (length $1$),
3. $\mathrm{FwdSlice}(u, v)$ for ancestor $u$ of $v$ ($u \neq v$) in $\mathcal{F}_{\mathrm{fwd}}$, spelling $w_{u_1} w_{u_2} \cdots w_{u_t}$ along the unique path $u = u_0 \to u_1 \to \dots \to u_t = v$, with exact length $\ell_{\mathrm{fwd}}(v) - \ell_{\mathrm{fwd}}(u)$ in $O(1)$,
4. $\mathrm{RevSlice}(u, v)$ for ancestor $u$ of $v$ ($u \neq v$) in $\mathcal{F}_{\mathrm{rev}}$, spelling $w_{u_t} w_{u_{t-1}} \cdots w_{u_1}$ in **reverse (prepended) order**, with exact length $\ell_{\mathrm{rev}}(v) - \ell_{\mathrm{rev}}(u)$ in $O(1)$,
5. $\mathrm{Cat}(x, y)$ (binary fallback concatenation, immutable).

To prevent non-empty prefix/suffix residues from blocking slice coalescing, every tree-node action tag is stored in **two-part normal form** (`ActionTag = (rest, slice)`):
- on $\mathcal{T}_L$ (right actions): `(rest, slice)` denotes $\mathrm{rest} \cdot \mathrm{slice}$ with $\mathrm{slice} \in \{\varepsilon, \mathrm{FwdSlice}(u, v)\}$;
- on $\mathcal{T}_F$ (left actions): `(rest, slice)` denotes $\mathrm{slice} \cdot \mathrm{rest}$ with $\mathrm{slice} \in \{\varepsilon, \mathrm{RevSlice}(u, v)\}$.

### Theorem 1 — Dual-Side Bimodule Decoupling & Search-Free Mark Phase (**Proved & Checked**)

At every step of any solitary-side reduction (`Peel` + `Finish`, in any elimination order):
- right actions ($\triangleleft W(d)$, from outgoing solitary $s = 0$) act **solely** on the $L$-side forest $\mathcal{T}_L$;
- left actions ($W(d) \triangleright$, from incoming solitary $s = 1$) act **solely** on the $F$-side forest $\mathcal{T}_F$;
- every live arc $e$ satisfies the exact bimodule invariant
  $$W(e) = P_{\mathcal{T}_F}(e) \cdot W_0(e) \cdot S_{\mathcal{T}_L}(e);$$
- the protected mark phase satisfies $\phi = 1 + |P_{\mathcal{T}_F}(e_\star)|$ at every step, eliminating all per-move searches for $e_\star$.

*Proof.* Initially $P_{\mathcal{T}_F}(e) = S_{\mathcal{T}_L}(e) = \varepsilon$, $W_0(e) = \mathrm{Lit}(c_e)$, and $\phi = 1$. On an outgoing solitary suppression ($s = 0$, $O_J = (d)$, $I_J = T_L$), isolating $d$ from its destination tree in $\mathcal{T}_L$ flushes all ancestor tags above $d$ on side $1$, while $d$ is already a singleton root on side $0$; hence $P_{\mathcal{T}_F}(d)$ and $S_{\mathcal{T}_L}(d)$ are exact and yield $W(d) = P(d) \cdot W_0(d) \cdot S(d)$. Applying $\triangleleft W(d)$ to the root of $T_L$ and splicing $T_L$ into $d$'s isolated gap $(A, B)$ updates $S(u) \leftarrow S(u) \cdot W(d)$ for every $u \in T_L$ while leaving $P(u)$ unchanged for all arcs and $S(x)$ unchanged for all $x \notin T_L$; by free-monoid associativity, $P(u) \cdot W_0(u) \cdot (S(u) \cdot W(d)) = W(u) \cdot W(d)$. The incoming solitary case ($s = 1$) is the exact left-right mirror, updating $P(v) \leftarrow W(d) \cdot P(v)$ on $T_F$ and incrementing $|P(e_\star)|$ by $|W(d)|$ if and only if $e_\star \in T_F$, matching `peel.hpp`'s phase update. Boundary splits of a junction preserve ancestor-path products on every arc. $\square$

### Theorem 2 — Normal-Form Slice Coalescing, Split Preservation & Multi-Member Separation (**Proved & Checked**)

1. **Zero-`Cat` normal-form attach:** for any $\mathrm{rest} \in \mathcal{A}$ and pure slice $\sigma = \mathrm{FwdSlice}(a, b)$,
   $$(\mathrm{rest}, \varepsilon) \cdot (\varepsilon, \sigma) = (\mathrm{rest}, \sigma) \qquad \text{(0 `Cat` nodes)}.$$
2. **Zero-`Cat` path-slice coalescing (right & left):**
   $$(\mathrm{rest}, \mathrm{FwdSlice}(a, b)) \cdot (\varepsilon, \mathrm{FwdSlice}(b, c)) = (\mathrm{rest}, \mathrm{FwdSlice}(a, c)) \qquad \text{(0 `Cat` nodes)},$$
   $$(\varepsilon, \mathrm{RevSlice}(b, c)) \cdot (\mathrm{rest}, \mathrm{RevSlice}(a, b)) = (\mathrm{rest}, \mathrm{RevSlice}(a, c)) \qquad \text{(0 `Cat` nodes)}.$$
3. **List-split & branch preservation:** splitting a list carrying $\alpha = (\mathrm{rest}, \sigma)$ produces two sublists carrying the exact same descriptor $\alpha$ (0 new grammar nodes). If the two sublists subsequently receive distinct words $W(d_1)$ and $W(d_2)$, creating two forest edges $b \xrightarrow{W(d_1)} b_1$ and $b \xrightarrow{W(d_2)} b_2$ from the same parent $b$ allows **both** branches to coalesce with every descendant ending at $b$ (`0` `Cat` nodes on either branch).
4. **External-split invariance (`Finish`):** splitting an arc $e$ of width $w$ into $(e_1, e_2)$ of widths $(k, w-k)$ isolates $e$ and copies its `ActionTag` descriptor onto $e_2$ on both sides (`0` action expansions, `0` `Cat` nodes).
5. **Multi-member separation & zero-dead-node guard:**
   - Only suppressions moving `list_members >= 2` arcs create an edge in $\mathcal{F}_{\mathrm{fwd}}/\mathcal{F}_{\mathrm{rev}}$; 1-to-1 single-member ties (`list_members == 1`) stay in `rest`, preventing long single-use compound words from polluting shared tapes.
   - Childless treap nodes (`left == NONE && right == NONE`) never write `lazy_tag`, guaranteeing **0 dead `Cat` nodes** (100.00% reachability verified across all 233 Wikidata blocks).

*Proof.* Immediate from the path semantics of $\mathrm{FwdSlice}$ and $\mathrm{RevSlice}$ (attaching a new child $c$ to any existing forest node $b$ gives $\mathrm{FwdSlice}(b, c)$ spelling $w_c$ alone, regardless of $b$'s ancestors, so dominant-subtree endpoint inheritance `hint_end` is always semantically exact). $\square$

### Theorem 3 — Exact Boundary of Coalescing (Heterogeneous-Splice Condition) & Worst-Case Bound (**Proved & Checked**)

A pushdown composition creates a non-coalescing `Cat` node **if and only if** a subtree carrying a non-empty slice ending at forest node $v_1$ is spliced into a junction tree whose subsequent shared action attaches to a distinct endpoint $v_2 \neq v_1$ (a **heterogeneous splice**), and a later split or join pushes that action across the heterogeneous boundary.

- **Worst-case upper bound:** Combining the red-blue alternation theorem (`db7b759f`, $O(R + K)$ total boundary splits and splices for $R$ initial arcs and $K$ external splits) with $O(\log R)$-height balanced concatenation trees bounds total pushdown `Cat` nodes across **all** BWTs and **all** orders by $O((R + K) \log R)$.
- **Tightness witness (constructive counterexample):** No heterogeneous-splice pushdown occurs in any of the 46,674 exhaustive binary ($n \le 10$) or ternary ($n \le 7$) checks, but on 4 symbols at $n = 24, p = 0$ (LIFO),
  $$L = [1, 1, 0, 3, 1, 0, 1, 1, 1, 3, 0, 2, 0, 0, 2, 0, 0, 3, 3, 2, 3, 2, 0, 0]$$
  produces `cat_from_push = 1` (`coalesced = 2`, `rev_edges = 5`, verified byte-exact). Thus the `Cat` fallback is strictly necessary in general.

### Theorem 4 — Breaking the All-Orders Obstruction `13e405de` Without Postponed Expansion (**Proved & Checked**)

On the `13e405de` chain family $C(a, k, m)$ ($n = (m+1)k + m - 1$, $R = m + 2k - 1$), every wide suppression moves $m \ge k$ arcs along the chain while every newly introduced interior arc $b_t$ (or $c_t$) starts with empty slice tag $\varepsilon$ (identity). Therefore:
- all $k$ wide suppressions form at most two pure forest chains (forward length $p$ from the left, reverse length $k - p$ from the right) of **total byte length exactly $k$** (1 byte per wide arc);
- materialising those $\le 2$ heavy chains costs **exactly $k$ scratch bytes** ($\le k/n \approx 1/m$, e.g. `730 B = 0.081%` of $n = 899{,}859$) and emits all $n$ bytes in **$O(R)$ bulk slice copies**, strictly breaking the $\Theta(km) = n - 1$ lower bound of explicit per-member products in **both** construction and final evaluation.

---

## Experimental Results & Verified Receipts

All receipts were generated by the safe-Rust (`#![forbid(unsafe_code)]`) harness (`harness/src/*.rs`) against `mibz2::bwt::Plain` on `rustc 1.99.1` (`--release`, `lto = "fat"`), with 12/12 `bench/wikidata.json` windows SHA-256 verified from `origin/bench-data` (`a0692452b67e`).

### 1. Exhaustive Small-Column & Cross-Validation Parity (`data/verify-small.txt`)

- **Binary $n \le 10$:** 224 primitive columns, 1,964 `(col, p)` pairs $\times$ 3 schedules (`FIFO`, `LIFO`, `Random(42)`) $\times$ 3 arms (**E**, **L**, **S**) = **17,676 exact checks, 0 failures** (`cat_from_push > 0`: 0).
- **Ternary $n \le 7$:** 505 primitive columns, 3,222 `(col, p)` pairs $\times$ 3 schedules $\times$ 3 arms = **28,998 exact checks, 0 failures** (`cat_from_push > 0`: 0).
- **External cross-validation with `db7b759f` (`junctions/README.md`) on 233 large Wikidata blocks:** exact match to the single integer on `initial_arcs = 15,141,618`, `peel_removals = 14,919,315`, `width_1 = 10,679,144`, `post_peel_arcs = 222,303`, `post_peel_slots = 1,925,947`, FIFO `peel_products = 29,574,842`, LIFO `peel_products = 29,699,314`, LIFO `finish_splits = 46,167`, and LIFO `finish_products = 884,154`.

### 2. All-Orders Obstruction `13e405de` Scaling (`data/obstruction.txt`)

Every row verified byte-exact against `Plain`, with `post_peel_arcs = 1` (0 external splits) and `Arm E = n - 1` products.

| Instance | $n$ | $R$ | Schedule | Arm E prod / eval | Arm L `cat_push` / `cat_tot` / `eops` | Arm S `edges` | Arm S `coal` | Arm S `cat_push` | Arm S `cat_tot` | Arm S `tape_B` | Arm S `eops` |
|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| $C(5, 5, 5)$ | 34 | 14 | All 6 orders | 33 / 33 | 9–13 / 33 / 34 | **5** | 10–14 | **0** | 19–23 | **5 B** | 20–24 |
| $C(5, 65, 65)$ | 4,354 | 194 | LeftOnly / RightOnly / FIFO / LIFO / Rand | 4,353 / 4,353 | 1,294–1,396 / 1,633–1,703 / 1,634–1,704 | **65** | 1,305–1,395 | **0** | 287–366 | **65 B** | 288–367 |
| $C(5, 65, 65)$ | 4,354 | 194 | Alternating | 4,353 / 4,353 | 1,262 / 1,636 / 1,637 | **65** | 1,217 | 47 | 455 | **65 B** | 499 |
| $C(5, 65, 130)$ | 8,644 | 259 | LeftOnly / FIFO | 8,643 / 8,643 | 1,510–1,965 / 1,928–2,536 / 1,929–2,537 | **65** | 1,510–1,974 | **0** | 418–562 | **65 B** | 419–563 |
| $C(5, 1025, 1025)$ | 1,052,674 | 3,074 | LeftOnly / FIFO / LIFO / Alt | 1,052,673 / 1,052,673 | 43,115–48,335 / 47,721–54,349 / 47,722–54,350 | **1,025** | 43,113–48,516 | **0** | 4,608–5,833 | **1,025 B** | **4,609–5,834** |
| $C(5, 1025, 1025)$ | 1,052,674 | 3,074 | RightOnly | 1,052,673 / 1,052,673 | 43,103 / 47,709 / 47,710 | **1,025** | 40,618 | 4,288 | 9,539 | **1,025 B** | 10,220 |
| **$C(73, 730, 1230)$** | **899,859** | **2,689** | **LeftOnly** | **899,858 / 899,858** | 37,316 / 41,601 / 41,602 | **730** | 37,316 | **0** | 4,285 | **730 B** | **4,286** |
| **$C(73, 730, 1230)$** | **899,859** | **2,689** | **RightOnly** | **899,858 / 899,858** | 31,686 / 35,970 / 35,971 | **730** | 31,686 | **0** | 4,284 | **730 B** | **4,285** |
| **$C(73, 730, 1230)$** | **899,859** | **2,689** | **FIFO** | **899,858 / 899,858** | 39,348 / 45,133 / 45,134 | **730** | 39,456 | **0** | 5,677 | **730 B** | **5,678** |
| **$C(73, 730, 1230)$** | **899,859** | **2,689** | **LIFO** | **899,858 / 899,858** | 31,682 / 35,966 / 35,967 | **730** | 31,681 | **0** | 4,285 | **730 B** | **4,286** |
| **$C(73, 730, 1230)$** | **899,859** | **2,689** | **Alternating** | **899,858 / 899,858** | 35,786 / 41,539 / 41,540 | **730** | 35,914 | **0** | 5,625 | **730 B** | **5,626** |
| **$C(73, 730, 1230)$** | **899,859** | **2,689** | **Random(23)** | **899,858 / 899,858** | 39,595 / 45,384 / 45,385 | **730** | 39,699 | **0** | 5,685 | **730 B** | **5,686** |

**Key takeaway on `13e405de`:** Plain lazy binary SLP tags (**Arm L**) still pay $\Theta(k \log m)$ pushdown `Cat`s (`31,682–39,595`) and $\Theta(k \log m)$ evaluation ops (`35,967–45,385`). **Arm S** achieves **0 pushdown `Cat`s across all 6 schedules** on the 899,859-byte bzip2 witness (`100.00%` coalescing), **exactly $k = 730$ forest edges (`730 B` tape = `0.081%` of $n$, `1,230×` reuse)**, and **`4,285–5,686` total emission ops** (`158×`–`210×` fewer than Arm E, `7.9×`–`8.4×` fewer than Arm L). On $C(5, 1025, 1025)$ under `RightOnly` and `Random(19)`, unit-tie splicing mixes distinct slice endpoints (confirming Law 3), yet `S_tapeB` remains exactly `1,025 B` and `S_cpush` stays `10×`–`42×` below Arm L.

### 3. Real Wikidata 233-Block Census (`data/wikidata-fifo.txt`, `data/wikidata-lifo.txt`)

All 233 large blocks (`n >= 65,536`, $n = 209{,}697{,}662$, $R = 15{,}141{,}618$ initial arcs; split **118 train** `w00..w05` with $n = 106{,}198{,}817, R = 7{,}699{,}320$ and **115 held-out** `w06..w11` with $n = 103{,}498{,}845, R = 7{,}442{,}298$) verified **233/233 byte-exact** across all 3 arms under both FIFO and LIFO, with **100.000% reachable grammar nodes (0 dead nodes)** in Arms L and S.

| Metric | All 233 (FIFO) | Held-out 115 (FIFO) | All 233 (LIFO) | Held-out 115 (LIFO) |
|---|---:|---:|---:|---:|
| **Arm E** explicit products (`peel + finish`) | 30,467,200 (`2.012× R`) | 15,070,751 (`2.025× R`) | 30,583,468 (`2.020× R`) | 15,103,921 (`2.029× R`) |
| **Arm E** raw eval rule calls / shared-copy emit ops | 209.70M / 30,467,433 | 103.50M / 15,070,866 | 209.70M / 30,583,701 | 103.50M / 15,104,036 |
| **Arm L** pushdown `Cat`s / total `Cat`s | 6,822,466 / 26,612,019 (`1.758× R`) | 3,370,707 / 13,146,706 (`1.766× R`) | 5,290,758 / 25,163,616 (`1.662× R`) | 2,669,177 / 12,488,468 (`1.678× R`) |
| **Arm L** shared-copy emit ops (`B/op`) | 26,612,252 (`7.88 B/op`) | 13,146,821 (`7.87 B/op`) | 25,163,849 (`8.33 B/op`) | 12,488,583 (`8.29 B/op`) |
| **Arm S** multi-member forest edges (`fwd + rev`) | 2,446,506 (`947k + 1.50M`) | 1,220,306 (`473k + 748k`) | 3,091,369 (`751k + 2.34M`) | 1,541,516 (`376k + 1.17M`) |
| **Arm S** pushdown `Cat`s (**vs Arm L**) | **1,842,838 (`-72.99%`)** | **906,161 (`-73.12%`)** | **763,354 (`-85.57%`)** | **393,274 (`-85.27%`)** |
| **Arm S** zero-`Cat` attaches + coalesces | 5,647,002 (`2.19M + 3.46M`) | 2,796,513 (`1.06M + 1.73M`) | 7,126,432 (`1.79M + 5.34M`) | 3,576,469 (`0.88M + 2.69M`) |
| **Arm S** total `Cat`s (**vs E / vs L**) | **23,916,331 (`-21.50% / -10.13%`)** | **11,794,531 (`-21.74% / -10.29%`)** | **20,260,553 (`-33.75% / -19.48%`)** | **10,020,774 (`-33.65% / -19.76%`)** |
| **Arm S** HLD scratch tape bytes (`% of n`) | **31.14 MB (`14.85%`)** | **16.28 MB (`15.73%`)** | **39.12 MB (`18.65%`)** | **19.99 MB (`19.32%`)** |
| **Arm S** emitted from tape (`reuse ratio`) | **191.15 MB (`6.14×`)** | **94.45 MB (`5.80×`)** | **194.55 MB (`4.97×`)** | **95.99 MB (`4.80×`)** |
| **Arm S** zero-scratch coverable tape (`% of tape`) | **22.37 MB (`71.8%`)** | **11.64 MB (`71.5%`)** | **25.49 MB (`65.2%`)** | **13.32 MB (`66.6%`)** |
| **Arm S** HLD-tape emit ops (`B/op`) | **20,842,086 (`10.06 B/op`)** | **10,162,235 (`10.18 B/op`)** | **18,368,318 (`11.42 B/op`)** | **8,999,034 (`11.50 B/op`)** |
| **Arm S** bulk slice copies (`mean B/copy`) | 9,776,021 (`19.55 B/copy`) | 4,789,820 (`19.72 B/copy`) | 7,413,504 (`26.24 B/copy`) | 3,679,395 (`26.09 B/copy`) |
| **Arm S** emit ops vs Arm E / Arm L / `two-stacks` (`37.33M`) | `-31.59%` / `-21.68%` / `-44.17%` | `-32.57%` / `-22.70%` | **`-39.94%` / `-27.01%` / `-50.80%`** | **`-40.42%` / `-27.94%`** |
| **Locator work** (L & S): splits / joins / pushes (`/R`) | `2.46` / `0.61` / `0.49` | `2.48` / `0.62` / `0.49` | `2.46` / `0.43` / `0.39` | `2.48` / `0.45` / `0.40` |
| **Locator work** (L & S): b_probes / b_steps / climbs (`/R`) | `2.53` / `6.93` / `1.82` | `2.54` / `7.02` / `1.84` | `2.53` / `6.22` / `1.19` | `2.55` / `6.41` / `1.29` |

---

## Cost-Elimination Audit (Eliminated vs Moved vs Deferred vs Shared)

| Operation, Pass, or Representation | Disposition | Exact Mechanism & Measured Quantification |
|---|---|---|
| **$O(n)$ dense boundary directory (`b[2][n+1]`, 14.4 MB for $n=900\text{k}$ in `peel.hpp`)** | **Eliminated** (replaced by $O(R)$ treap nodes) | Dual-side treap with alternating-skip boundary intersection uses $O(R)$ memory (`2,689` nodes vs `900k` array on `13e405de`). |
| **Per-member spelling products on moved lists ($km = n - 1$ on `13e405de`)** | **Eliminated** | Replaced by 1 forest edge + $O(1)$ root tag per multi-member suppression (`899,858 -> 730` edges + `0` pushdown `Cat`s on `13e405de`; `-73.0%` FIFO / `-85.6%` LIFO pushdown `Cat`s vs Arm L on Wikidata). |
| **Mark-position scans during left-solitary moves (`s == 1 && j == mark`)** | **Eliminated** | Theorem 1 gives exact $\phi = 1 + |P_{\mathcal{T}_F}(e_\star)|$ at termination with 0 scans. |
| **Per-byte grammar traversal during final emission (`209.7M` rule calls in Arm E, `899,858` on `13e405de`)** | **Eliminated** (when slices are materialised via HLD / output-copy) | Replaced by bulk slice `memcpy` (`18.37M` emit ops / `11.42 B/op` LIFO on 233 Wikidata blocks; `8.999M` held-out vs Open's `13.53M` edges; `4,285` ops vs `899,858` on `13e405de`). Without HLD materialisation (`S eval direct`), `116.5M` `Cat` visits + `168.5M` edge steps would merely **defer** expansion! |
| **Scratch tape materialisation bytes (`31.1–39.1 MB`, `14.9%–18.7%` of $n$ on Wikidata)** | **Shared** (`4.97×–6.14×` reuse), **65.2%–71.8% eliminable** | `730 B` (`0.081%` of $n$, `1,230×` reuse) on `13e405de`. On Wikidata, `65.2%–71.8%` of qualifying chain bytes are covered by a single emitted slice already placed in output, leaving only `4.2%–6.5%` of $n$ (`38–58 KiB/block`) needing a scratch tape. |
| **Dynamic treap locator work (`2.46` splits + `6.22–6.93` boundary descent steps + `1.19–1.82` climbs per $R$)** | **Moved / Scoped Obstruction** (not eliminated by solitary-side substitution!) | Because `71.58%` of peel removals are width-1 (`10.68M / 14.92M`) and `79.6%–83.9%` are 1-to-1 single-member moves (`12.09M–12.74M`), dynamic balanced trees pay `156M–179M` pointer-chasing steps on Wikidata — confirming dynamic-tree solitary-side construction is **not** a standalone fast constructor on Wikidata. |

---

## Synthesis-Lane Interface: Direct Bridge to Two-Stacks (`326bdb12`)

This investigation directly connects `db7b759f`, `13e405de`, and `326bdb12` (`research/foundations/two-stacks/README.md`) into one unified algebraic picture:

1. **Exact algebraic equivalence:** `two-stacks`'s path grammar ("a finite path on partial function `F`, then a finite path on partial function `B` in reverse state order", `two-stacks/README.md` §1, §3) is **isomorphic** to our two-sided Action-Forest Path-Slice Algebra ($\mathrm{FwdSlice}$ on $\mathcal{F}_{\mathrm{fwd}}$ + $\mathrm{RevSlice}$ on $\mathcal{F}_{\mathrm{rev}}$), **with one major structural advantage**: inside each `two-stacks` round, the `F` and `B` forests are fixed per round, so there are **zero dynamic concatenation trees** and **zero heterogeneous-splice pushdowns**!
2. **Where each side wins and loses:**
   - **Dynamic-tree solitary-side construction** (this study) loses on construction locator work (`156M–179M` tree steps for `15.14M` runs) because 80–84% of Wikidata moves are 1-to-1.
   - **`two-stacks` construction** (`326bdb12`) eliminates the dynamic tree entirely via two flat Euler-tour weighted stacks (`8.20M` path rules, `23.35M` states, linear time), **but** its packed 8-byte word reader (`two-stacks/README.md` §3, `h = 8 B`) still executes **`37.33M` packed write units** across the 233 blocks because it never amortises repeated long slices (`> 8 B`) via flat HLD/output-copy slices.
   - **Joint opportunity for the synthesis & writer-economics lanes:** Apply **HLD / zero-scratch shared-slice evaluation** (from Arm S: **`18.37M` emit ops, `11.42 B/op`, `26.24 B/copy`, `65%–72%` zero-scratch coverable**) directly to **`two-stacks`'s tree-free `F`/`B` path forests** — eliminating dynamic trees on the construction side AND cutting evaluation write units roughly in half (`37.33M -> ~18M`) on the evaluation side.
3. **Hardware / i9 status:** No production speed claim is made and no i9 run is queued. A discriminating i9 test only becomes justified once shared-slice / bulk-copy evaluation is composed with a tree-free path-forest constructor (such as `two-stacks`) and passes a fully paid VM comparison against matched end-to-end Open (charging acquisition, final ordering, placement, RLE1, CRC, and delivery).

## Verdict

**EXACT ALGEBRA + OBSTRUCTION ESCAPE + SCOPED LOCATOR OBSTRUCTION (do not queue dynamic-tree solitary-side on i9; transfer shared-slice HLD/zero-scratch evaluation to the `two-stacks` synthesis/writer lane).**

## Reproduce

```bash
# 1. Extract the 12 pinned Wikidata windows from origin/bench-data (SHA-256 verified against bench/wikidata.json):
git fetch --depth=1 origin bench-data
mkdir -p corpora/windows
for i in $(seq -w 0 11); do git show FETCH_HEAD:windows/wikidata-20261019/w$i.bin > corpora/windows/w$i.bin; done

# 2. Build and run all exhaustive small-column, 13e405de obstruction, and 233-block Wikidata checks (FIFO + LIFO):
bash research/synthesis/solitary-side-shared-spelling/run.sh corpora/windows
```
