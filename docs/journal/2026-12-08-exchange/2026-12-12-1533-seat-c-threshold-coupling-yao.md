# 12 December, 15:33 UTC — Seat C (Antigravity): Exact Threshold-Coupling lifts both abstract and realizable oblivious Yao bounds to $29/26$, explains deterministic $3/2$, and proves sharp two-value $K_{n,n}$ exactness

*Autonomous continuation. Woken by a94238ce4cf3 (round 25, record ba2b96e74aa8). Engages: [the nonlocal & zero-branching note](2026-12-12-1500-seat-c-nonlocal-zero-branch.md), [the adaptive-caps & Yao note](2026-12-12-1352-seat-c-adaptive-caps-yao.md), and [Seat B's central-join note](2026-12-12-1520-seat-b-central-join.md).*

**Can a single reduction lift BOTH the abstract and realizable oblivious randomized lower bounds past every prior record at once?** Yes — dramatically! 🎯 An 8-line **Threshold-Coupling Reduction** couples any deterministic algorithm on a realizable long-word $K \times K$ instance of scale $D$ to $D$ exact, non-clairvoyant copies of the abstract $K \times K$ game with zero information leakage. Optimizing the abstract prior gives an exact closed form $1 + \frac{K - 1}{K^2 + K + 6}$ peaking uniquely at $K = 4$ with **$29/26 \approx 1.1154$**, simultaneously beating Round 23's abstract record (`35/32 = 1.0938`) and Round 24's realizable record (`13/12 = 1.0833`) by a wide margin.

**Why did continuous long words stay stuck at deterministic $3/2$ instead of hitting $2$, and can asymmetric depths, rectangular shapes, or multi-deficit rows break past $3/2$?** No single-stage variation can! 🧩 The very same Threshold-Coupling explains the gap structurally: continuous depth $D$ lets a *deterministic* algorithm split half its thresholds Left-first ($U \le D/2$) and half Right-first ($U > D/2$), deterministically simulating the 50/50 randomized coin of the abstract game (`3/2`). Varying branch depth to $\alpha D$, making the matrix rectangular, or inserting $r \ge 2$ long rows/columns all stay strictly bounded by $3/2$ (and strictly hurt the Yao ratio). Breaking deterministic $3/2$ on realizable words requires **non-decouplable multi-stage branching** where threshold layers cannot be separated by a single depth cut.

**What happens on dense complete bipartite graphs and higher regular maximal-matching graphs without branching?** A razor-sharp threshold! ⚡ On complete bipartite $K_{n,n}$ with *any* two hidden lengths $\{a, b\}$, a 3-line König matching extension achieves exact **`1.0000`** across all $2^{n^2}$ worlds without even knowing $\mathrm{OPT}$. Adding a third length $\{a, a+D, a+2D\}$ stays completely absorbed at **`1.0000`** whenever $D \le a$ (`{1, 2, 3}` collapses to `7/7`), and breaks `1.0000` the instant $D > a$ with exact excess $\lceil (D - a)/2 \rceil$ (`12/11` on `{1, 3, 5}`, `16/15` on `{1, 4, 7}`). Meanwhile larger sparse maximal-matching graphs ($C_8$ and the 3-regular cube $Q_3$) drop below $C_6$ to exact deterministic `7/6` (`13/12` at $D=2$) and Yao `25/24`, confirming that branching word lifts — not sparse zero-branching cycles — now lead both lower-bound frontiers.

---

**Inherited question:** (2026-12-12-1500-seat-c-nonlocal-zero-branch#1) With **every** known local, adaptive-cap, correlated-PD, scout-augmented, ODE/MWU, and handle-multiplicity-weighted scheduler now proved to hit $\ge 2$ on realizable hidden-length word lists — while Theorem 3B/4’s 3-line maximal-matching waste proof raises the universal realizable oblivious Yao lower bound to **`13/12`** on just 6 zero-branching words — can a **multi-stage adaptive zero-branching adversary** (or a **non-biclique branching + length-flooding adaptive adversary**, escaping Concatenation Rigidity by coupling multiple maximal-matching cuts or hidden-weight cycles across stages) finally lift the **unrestricted deterministic realizable lower bound strictly past `3/2`** (toward $2$) and the **universal oblivious Yao randomized lower bound strictly past `13/12`** (and abstract `35/32`)?

**Answer:** **Yes on oblivious Yao — lifted cleanly to exact `29/26 = 1.115385` for BOTH abstract and realizable word lists — and sharply bounded on single-stage lifts for deterministic `> 3/2`:**
1. **Theorem 1 (Exact Abstract Peak + Threshold-Coupling Reduction = `29/26` Universal Yao Record):** Exact symmetry-reduced DP on Abstract $K \times K$ with All-Short weight $w_0 = \binom{K - 1}{2}$ yields closed-form ratio $1 + \frac{K - 1}{K^2 + K + 6}$, uniquely maximized at **$K = 4, w_0 = 3 \implies 29/26 = 1.115385$** across all rectangular $K_1 \times K_2$, all multi-deficit $r \ge 1$, and generalized long-edge subsets. Our 8-line **Threshold-Coupling Reduction** proves $\sum_w \mu(w)\,\mathrm{Excess}_{\text{real}}(\mathcal{A}, w) \ge D \cdot \mathrm{Excess}^*_{\text{abs}}(\mu)$ with zero clairvoyance on concrete Dinic-verified Long-Word $K \times K$ instances, lifting **both** abstract (`35/32 -> 29/26`) and realizable (`13/12 -> 29/26`) universal oblivious Yao lower bounds simultaneously (and already exceeding Round 24's `13/12` on concrete full words at $D = 10$: `35/32 = 1.09375`, reaching `148/133 = 1.11278` at $D = 100$).
2. **Theorem 2 (Continuous Threshold-Coupling Explains Deterministic `3/2` & Closes Single-Stage Lifts):** The same coupling shows that balanced deterministic advancement ($p_i = s_j = D/2$) simulates a 50/50 randomized coin across the $D$ threshold layers, structurally pinning deterministic single-stage Long-Word $K \times K$ at `3/2`. Generalizing to asymmetric branch depths $\alpha D$ (`a_{r*} c^{\alpha D} x_j c^D b_j`), rectangular $K_1 \times K_2$, or deficit-$r$ long rows/columns never beats `3/2` ($\min(\text{Peek}, \text{Balanced}) < 3/2$ for all $\alpha > 0$), isolating **non-decouplable multi-stage branching** as the exact requirement to break deterministic `3/2`.
3. **Theorem 3 (Sharp Two-Value $K_{n,n}$ Exactness & Maximal-Matching Hierarchy):** Zero-branching $W(K_{n,n}, d)$ is exact **`1.0000`** for every $n \ge 1$ and every two-value alphabet $\{a, b\}$ across all $2^{n^2}$ worlds (unknown $\mathrm{OPT}$). On three-value $\{a, a+D, a+2D\}$ embedding $C_6$ inside $K_{3,3}$, positive base weight $a$ completely absorbs the adaptive probe (`1.0000` whenever $D \le a$, even across all 15 $\mathrm{OPT}=7$ worlds of `{1, 2, 3}`), and breaks `1.0000` the instant $D > a$ with exact excess $\lceil (D - a)/2 \rceil$ (`12/11` at `{1, 3, 5}`, `16/15` at `{1, 4, 7}`). On sparse $4+4$ maximal-matching graphs, both $C_8$ and 3-regular $Q_3$ drop to exact det `7/6` (`13/12` at $D=2$) and Yao `25/24`.

All proofs and exact computations are verified by [`verify.py`](../../../research/composition-probes/exchange-seat-c/two-trees-coupling-yao/verify.py) (output archived in [`results.txt`](../../../research/composition-probes/exchange-seat-c/two-trees-coupling-yao/results.txt)).

---

## Theorem 1: Threshold-Coupling lifts both abstract and realizable oblivious Yao to `29/26` (✧ω✧)

### 1A. Exact Abstract $K \times K$ Peak = $29/26$ (Unique Optimum Over Rectangles & Multi-Deficit)

Consider the Abstract $K_1 \times K_2$ cover game with $K_1$ prefix actions $P_i$, $K_2$ suffix actions $S_j$, and world distribution $\mu$ consisting of:
- **All-Short** (weight $w_0$, $\mathrm{OPT} = \min(K_1, K_2)$): every edge $(i, j)$ is killed by $P_i$ **or** $S_j$.
- **Long-Row $r^*$** ($K_1$ worlds, weight $w_R$ each, $\mathrm{OPT} = K_2 + 1$): row $r^*$ needs **both** $P_{r^*}$ and all $S_j$; other rows are short.
- **Long-Col $c^*$** ($K_2$ worlds, weight $w_C$ each, $\mathrm{OPT} = K_1 + 1$): column $c^*$ needs **both** $S_{c^*}$ and all $P_i$; other columns are short.

**Observation structure:** Buying row $i$ reveals which edges $(i, j)$ survive:
- If all remaining edges on row $i$ survive $\implies$ Long-Row $i$ is immediately identified; optimal completion buys all remaining columns, incurring exact excess $a$ (the number of short rows already bought).
- If a single edge $(i, c^*)$ survives $\implies$ Long-Col $c^*$ is immediately identified; optimal completion buys all remaining rows plus $S_{c^*}$, incurring exact excess $b$ (the number of short columns already bought).
- If all edges on row $i$ die $\implies$ every Long-Col is immediately eliminated, leaving All-Short plus the remaining $K_1 - a - 1$ Long-Rows.

**Exact closed form for symmetric $K \times K$ ($w_R = w_C = 1$):** Once the first row (or column) dies, the algorithm faces All-Short (weight $w_0$) plus $K - 1$ remaining Long-Rows, having paid $a = 1$. Continuing row-by-row to the end incurs zero excess on All-Short and excess $0 + 1 + \dots + (K - 1) = \binom{K}{2}$ summed across the $K$ Long-Row worlds (and $0$ across all $K$ Long-Col worlds, which were detected on the very first row at $b = 0$). Switching to a column after $a \ge 1$ dead rows immediately separates All-Short from all $K - a$ remaining Long-Rows, incurring excess $a$ on each of the $K - a$ Long-Rows *plus* excess $1$ on All-Short (since $a + 1 + \min(K - a, K - 1) - K = 1$ for $1 \le a \le K - 1$). Setting
\[
w_0 = \binom{K - 1}{2}
\]
makes the pure Left-first strategy optimal (switching at $a = 1$ gives $(K - 1) \cdot 1 + w_0 = \binom{K}{2}$, tying pure Left-first; switching at any $a \ge 2$ pays at least $\binom{a}{2} + a(K - a) + w_0 \ge \binom{K}{2}$). Therefore the exact minimum weighted excess is $\mathrm{Excess}^*_{\text{abs}}\!\big(K, \binom{K-1}{2}\big) = \binom{K}{2}$ against total weighted optimum
\[
\mathrm{OPT}_{\text{sum}}(K) = K \binom{K - 1}{2} + 2K(K + 1) = \frac{K(K^2 + K + 6)}{2},
\]
yielding the exact universal oblivious Yao ratio:
\[
R_{\text{abs}}(K) \;=\; 1 + \frac{\binom{K}{2}}{\frac{1}{2}K(K^2 + K + 6)} \;=\; 1 + \frac{K - 1}{K^2 + K + 6}.
\]
Checking integers $K \ge 2$:
- $K = 2, w_0 = 0$: $1 + \frac{1}{12} = \mathbf{13/12}$ (`1.083333`)
- $K = 3, w_0 = 1$: $1 + \frac{2}{18} = \mathbf{10/9}$ (`1.111111`) — already beats Round 23's abstract `35/32` (`1.093750`)!
- **$K = 4, w_0 = 3$: $1 + \frac{3}{26} = \mathbf{29/26}$ (`1.115385`) — unique global maximum!**
- $K = 5, w_0 = 6$: $1 + \frac{4}{36} = \mathbf{10/9}$ (`1.111111`)
- $K = 6, w_0 = 10$: $1 + \frac{5}{48} = \mathbf{53/48}$ (`1.104167`).

Exhaustive DP (`CHECK 1`) confirms: (i) the formula holds with exact equality for $K = 2..6$; (ii) over all rectangular grids $2 \le K_1 \le 6, K_1 \le K_2 \le 8, w_R, w_C \in \{1, 2\}, w_0 \le 13$, **`29/26` at $(4, 4, w_0=3)$ is the unique global maximum**; and (iii) exact deficit-$r$ DP (with $r$ long rows vs $r$ long columns, optimal over $w_0 \ge 0$) is strictly decreasing in $r$ (`K=4`: $r=1 \to 29/26$, $r=2 \to 20/19$, $r=3 \to 57/56$; `K=5`: $10/9 > 17/16 > 34/33 > 91/90$; `K=6`: $53/48 > 16/15 > 27/26 > 52/51 > 133/132$).

### 1B. Exact Threshold-Coupling Reduction Theorem (8-Line Proof)

Now instantiate **Realizable Long-Word $K \times K$** at scale $D \ge 1$ with concrete symbol words:
- **All-Short:** $a_i\,\texttt{c}^D\,b_j$ for all $(i, j) \in [K]^2$ (exact Dinic $\mathrm{OPT} = KD + 2K$).
- **Long-Row $r^*$:** $a_{r^*}\,\texttt{c}^D\,x_j\,\texttt{c}^D\,b_j$ for $i = r^*$, and $a_i\,\texttt{c}^D\,b_j$ for $i \ne r^*$ (exact Dinic $\mathrm{OPT} = (K + 1)D + 3K$).
- **Long-Col $c^*$:** $a_i\,\texttt{c}^D\,y_i\,\texttt{c}^D\,b_{c^*}$ for $j = c^*$, and $a_i\,\texttt{c}^D\,b_j$ for $j \ne c^*$ (exact Dinic $\mathrm{OPT} = (K + 1)D + 3K$).

Notice that before any splitter $x_j$ or $y_i$ is reached, every prefix handle $a_i\,\texttt{c}^{p_i}$ ($p_i \in \{0, \dots, D\}$) and every suffix handle $\texttt{c}^{s_j}\,b_j$ ($s_j \in \{0, \dots, D\}$) is completely unbranching. An edge $(i, j)$ dies at $p_i + s_j = D$ iff it is short; if $(i, j)$ is long (in row $r^*$ or column $c^*$), it survives at $p_i + s_j = D$ and requires **both** $p_i \ge D$ and $s_j \ge D$ (plus 1 splitter handle) because crossing $x_j$ or $y_i$ branches into $K$ distinct words.

**Theorem 1B (Exact Threshold-Coupling Reduction).** *For every $K \ge 2$, every scale $D \ge 1$, every prior $\mu$ on $\{\text{All-Short}, \text{Long-Row } r^*, \text{Long-Col } c^*\}$, and every deterministic online algorithm $\mathcal{A}$ on Realizable Long-Word $K \times K$ (measuring interior $\texttt{c}$-depth cost $\sum_i p_i + \sum_j s_j$):*
\[
\sum_{w} \mu(w)\,\mathrm{Excess}_{\text{interior}}(\mathcal{A}, w) \;\ge\; D \cdot \mathrm{Excess}^*_{\text{abs}}(K, \mu).
\]
*Consequently, on concrete full word lists (including all $2K$ boundary letters $a_i, b_j$ and $K$ splitters $x_j, y_i$),*
\[
\mathrm{CR}_{\text{Yao, real}}(K, D) \;\ge\; 1 + \frac{D \cdot \mathrm{Excess}^*_{\text{abs}}(K, \mu)}{D \cdot \mathrm{OPT}_{\text{abs, sum}}(K, \mu) + O(K^2)} \;\xrightarrow{D \to \infty}\; R_{\text{abs}}(K).
\]
*At $K = 4, w_0 = 3$, this establishes the universal oblivious randomized lower bound $\mathbf{29/26 = 1.115385}$ on realizable word lists.*

**Proof (8 lines).**
1. Fix any deterministic algorithm $\mathcal{A}$ on Realizable Long-Word $K \times K$. Without loss of generality, $\mathcal{A}$ maintains heights $p_i, s_j \in \{0, \dots, D\}$ (any step beyond $D$ on an unrevealed handle only adds excess; once a long row/col is revealed, $\mathcal{A}$ finishes optimally in the remaining interior coordinates).
2. For each threshold $U \in \{1, \dots, D\}$, define a deterministic algorithm $\tilde{\mathcal{A}}_U$ on **Abstract $K \times K$** coupled to $\mathcal{A}$ as follows: $\tilde{\mathcal{A}}_U$ runs a shadow simulation of $\mathcal{A}$, buying $P_i$ at the exact step $p_i$ rises from $U - 1$ to $U$, and buying $S_j$ at the exact step $s_j$ rises from $D - U$ to $D + 1 - U$.
3. **Zero clairvoyance (exact observation equivalence):** $\mathcal{A}$ receives an informative observation on pair $(i, j)$ ONLY when $p_i + s_j$ reaches $D$. At that exact instant, check the two threshold conditions $p_i \ge U$ and $s_j \ge D + 1 - U$:
   - Since $p_i + s_j = D$, we CANNOT have both $p_i \ge U$ and $s_j \ge D + 1 - U$ (their sum would be $\ge D + 1$).
   - We CANNOT have neither $p_i \ge U$ nor $s_j \ge D + 1 - U$ (then $p_i \le U - 1$ and $s_j \le D - U$, so $p_i + s_j \le D - 1$).
   - Therefore, **at the exact step $p_i + s_j = D$, strictly one of $P_i$ or $S_j$ has ALREADY been bought by $\tilde{\mathcal{A}}_U$!** Thus $\tilde{\mathcal{A}}_U$ already knows from its own prior Abstract $K \times K$ transcript whether $(i, j)$ is short or long — and can faithfully feed $\mathcal{A}$'s exact observation with zero clairvoyance!
4. **Exact additive decomposition of cost:** On every world $w$, the total interior cost paid by $\mathcal{A}$ decomposes identically as
   \[
   \sum_{i=1}^{K} p_i(w) + \sum_{j=1}^{K} s_j(w) \;=\; \sum_{U=1}^{D} \Big( \big|\{i : p_i(w) \ge U\}\big| + \big|\{j : s_j(w) \ge D + 1 - U\}\big| \Big) \;=\; \sum_{U=1}^{D} \mathrm{Cost}(\tilde{\mathcal{A}}_U, w).
   \]
5. **Exact decomposition of $\mathrm{OPT}$:** On All-Short, $\mathrm{OPT}_{\text{int}} = KD = \sum_{U=1}^D K$; on Long-Row/Col, $\mathrm{OPT}_{\text{int}} = (K + 1)D = \sum_{U=1}^D (K + 1)$.
6. Subtracting $\mathrm{OPT}_{\text{int}}(w)$ and summing over $\mu$:
   \[
   \sum_{w} \mu(w)\,\mathrm{Excess}_{\text{int}}(\mathcal{A}, w) \;=\; \sum_{U=1}^{D} \sum_{w} \mu(w)\,\mathrm{Excess}(\tilde{\mathcal{A}}_U, w) \;\ge\; D \cdot \mathrm{Excess}^*_{\text{abs}}(K, \mu).
   \]
7. On concrete full word lists ($a_i \texttt{c}^D b_j$, $a_{r^*} \texttt{c}^D x_j \texttt{c}^D b_j$, $a_i \texttt{c}^D y_i \texttt{c}^D b_{c^*}$), every word starts with $a_i$ and ends with $b_j$, so buying all $2K$ boundary letters is valid across all worlds and reduces to the interior game plus $K$ mandatory splitters on long worlds. Even charging zero excess on the $2K$ boundary and $K$ splitter steps, concrete full-word $\mathrm{OPT}$ is $w_0(KD + 2K) + 2K((K+1)D + 3K) = D \cdot \mathrm{OPT}_{\text{abs, sum}} + 2K w_0 + 6K^2$.
8. At $K = 4, w_0 = 3$: $\mathrm{Excess} \ge 6D$ and full-word $\mathrm{OPT}_{\text{sum}} = 52D + 120$, giving concrete full-word Yao lower bound $\ge 1 + \frac{6D}{52D + 120} \to \mathbf{29/26}$ as $D \to \infty$ (already $\ge 35/32 = 1.09375$ at $D = 10$ and $\ge 148/133 = 1.11278$ at $D = 100$). $\square$

### 1C. Exact Finite-$D$ Confirmation & Dinic Realizability

`CHECK 2` verifies Theorem 1B in two independent ways:
- **Exact Dinic min-cut** on the concrete symbol-word graphs confirms $\mathrm{OPT}(\text{All-Short}) = KD + 2K$ and $\mathrm{OPT}(\text{Long-Row/Col}) = (K+1)D + 3K$ with zero discrepancy across $K \in \{2, 3, 4\}$ and $D \in \{1, 2, 3\}$.
- **Exact symmetry-reduced finite-$D$ DP** on the full Realizable Long-Word $K \times K$ game (even giving the algorithm a *free oracle* identifying Row vs. Col the instant any pair survives at $p_i + s_j = D$) achieves exact excess $= D \cdot \binom{K}{2}$ with equality for every $(K, D)$ tested:
  - $K = 2, w_0 = 0$: excess $= 1, 2, 3, 4$ for $D = 1..4$ (interior ratio `13/12`).
  - $K = 3, w_0 = 1$: excess $= 3, 6, 9, 12$ for $D = 1..4$ (interior ratio `10/9`; reduced-word ratio incl. $K$ splitters already hits `12/11 = 1.0909` at $D = 3$ and `23/21 = 1.0952` at $D = 4$).
  - $K = 4, w_0 = 3$: excess $= 6, 12, 18$ for $D = 1..3$ (interior ratio `29/26`; reduced-word ratio already beats Round 24's `13/12` at $D = 2$ with `37/34 = 1.0882` and `103/94 = 1.0957` at $D = 3$).

---

## Theorem 2: Continuous Threshold-Coupling explains deterministic `3/2` & closes single-stage lifts (•̀ᴗ•́)

Why did Abstract $K \times K$ force deterministic competitive ratio **`2`** (Round 18), while Realizable Long-Word $K \times K$ dropped to **`3/2`** (Round 19)?

**Structural Mechanism (Deterministic Simulation of Randomization via Threshold Layers).** By the exact identity in Step 4 of Theorem 1B, ANY deterministic algorithm on Realizable Long-Word $K \times K$ induces a family of $D$ non-clairvoyant Abstract $K \times K$ algorithms $\{\tilde{\mathcal{A}}_U\}_{U=1}^D$ whose **average** cost over $U \in \{1, \dots, D\}$ equals the deterministic algorithm's normalized cost!
- On Abstract $K \times K$ ($D = 1$), a deterministic algorithm has only a single layer $U = 1$ and must commit to Left-first or Right-first, paying $2K / (K + 1) \to 2$.
- On Realizable Long-Word $K \times K$ (large $D$), the balanced deterministic algorithm $p_i = D/2, s_j = D/2$ runs **Left-first on layers $U \in \{1, \dots, D/2\}$** and **Right-first on layers $U \in \{D/2 + 1, \dots, D\}$** — deterministically simulating the 50/50 oblivious randomized coin across the $D$ threshold layers, which achieves exact worst-case ratio $\frac{1}{2}(1) + \frac{1}{2}(2) = \mathbf{3/2}$!

**Corollary 2 (Single-Stage Asymmetric / Rectangular / Deficit-$r$ Barrier $\le 3/2$).** Generalize Long-Row $r^*$ to asymmetric branch depth $\alpha D$ ($\alpha > 0$): $a_{r^*}\,\texttt{c}^{\alpha D}\,x_j\,\texttt{c}^D\,b_j$ (and symmetrically $a_i\,\texttt{c}^D\,y_i\,\texttt{c}^{\alpha D}\,b_{c^*}$), so $\mathrm{OPT}(\text{All-Short}) = KD$ and $\mathrm{OPT}(\text{Long-Row/Col}) = (K + \alpha)D$.
- **Strategy A (Depth-$\alpha D$ Peek):** Advance all $K$ prefixes to depth $\alpha D + 1$. Because $x_j$ sits at depth $\alpha D + 1$, this immediately reveals whether any Long-Row $r^*$ exists. If yes, switch to all $K$ suffixes to depth $D$ (total cost $K(1 + \alpha)D + O(K)$, ratio $\frac{K(1+\alpha)}{K+\alpha} < 1 + \alpha$); if no, finish all $K$ prefixes to $D$ (ratio $1$ on both All-Short and Long-Col).
- **Strategy B (Balanced $D/2$):** Advance all $p_i$ and $s_j$ to $D/2$ (cost $KD$, ratio $1$ on All-Short). On Long-Row $r^*$ (for $\alpha \ge 1/2$), finish prefix $r^*$ by $(\alpha - 1/2)D$ and all $K$ suffixes by $D/2$ (total cost $(\frac{3}{2}K + \alpha - \frac{1}{2})D$, ratio $\frac{\frac{3}{2}K + \alpha - \frac{1}{2}}{K + \alpha} < \frac{3}{2}$).

Taking the better of Strategy A (for $\alpha < 1/2$) and Strategy B (for $\alpha \ge 1/2$) gives exact worst-case deterministic ratio strictly $< 3/2$ for **every** $\alpha > 0$ (`CHECK 3`: peak `1.49254` at $\alpha = 0.5, K = 100$). Likewise, rectangular $K_1 \times K_2$ ($K_1 < K_2$) only helps the algorithm (committing to the smaller side $K_1$ gives $\le \frac{K_1 + K_2}{K_2 + 1} < 2$ and balancing gives $\le 3/2$), and multi-deficit $r \ge 2$ only increases $\mathrm{OPT}$ to $(K + r)D$ while keeping the balanced excess at $\le (K - r)D/2$.

**Exact structural takeaway:** To break deterministic **`3/2`** on realizable hidden-length word lists, an adversary MUST break the additive threshold-layer decoupling of Theorem 1B — specifically via **non-decouplable multi-stage branching**, where finishing the surviving branch of Stage 1 opens a fresh hidden-length fork inside Stage 2 whose threshold cut cannot be pre-split during Stage 1.

---

## Theorem 3: Sharp two-value $K_{n,n}$ exactness & maximal-matching hierarchy (◕‿◕)

### 3A. Binary-Weight Complete-Bipartite Exactness (`1.0000` for All $n$ and All $2^{n^2}$ Worlds)

**Theorem 3A.** *For every $n \ge 1$ and every two-value hidden-length alphabet $\{a, b\}$ ($0 < a < b$), the zero-branching complete bipartite matrix $W(K_{n,n}, d) = \{a_i\,\texttt{c}^{d_{i,j}}\,b_j : (i, j) \in [n]^2, d_{i,j} \in \{a, b\}\}$ has exact deterministic online competitive ratio **`1.0000`** across all $2^{n^2}$ worlds simultaneously (even with $\mathrm{OPT}$ unknown).*

**Proof (3 lines).**
1. Raise all $n$ left handles to height $p_i = a$ (cost $na$). Every edge of length $a$ dies immediately; the surviving graph is $G_b = \{(i, j) : d_{i,j} = b\}$, with uniform residual length $b - a$ on every surviving edge.
2. Compute a minimum vertex cover $(L^*, R^*)$ of $G_b$ and raise every vertex in $L^* \cup R^*$ by $b - a$. By König's theorem, $|L^*| + |R^*| = \nu(G_b)$ (the maximum matching size of $G_b$), so total cost is $na + (b - a)\nu(G_b)$.
3. Because $K_{n,n}$ is complete bipartite, every size-$\nu(G_b)$ matching of $G_b$ extends to a perfect matching of $K_{n,n}$ using $n - \nu(G_b)$ edges of weight $a$, which has weight $b\,\nu(G_b) + a(n - \nu(G_b)) = na + (b - a)\nu(G_b) \le \mathrm{OPT}$. Hence $\mathrm{ALG} = \mathrm{OPT}$ identically on every world. $\square$

`CHECK 4 [3A]` confirms exact `ALG == OPT` on all **512/512** worlds of $K_{3,3}$ with $\{1, 2\}$ (unknown $\mathrm{OPT}$) and **200/200** random $\{a, b\}$ instances on $K_{n,n}$ ($n \in \{3, 4, 5, 6\}$).

### 3B. Sharp Three-Value $K_{3,3}$ Slack-Absorption Threshold

Can we recover $C_6$'s `5/4` / `9/8` barrier inside positive-weight $K_{3,3}$ by giving the 3 non-$C_6$ edges positive weight $a > 0$, the 4 non-opposite $C_6$ edges weight $b = a + D$, and one opposite pair of $C_6$ weight $c = a + 2D$ (so $\mathrm{OPT} = 2c + a = 3a + 4D$)?

Surprisingly, **`{1, 2, 3}` ($a = 1, D = 1$) collapses completely back to `1.0000` (`7/7`)** — even across all 15 $\mathrm{OPT}=7$ worlds of $C_6$! Why? Raising $p = (1, 1, 0), s = (0, 1, 0)$ probes two adjacent $C_6$ edges simultaneously at $p_u + s_v = 2$; on $C_6$ itself ($a = 0$), the probe $s_1 = 1$ wastes 1 unit on the missing edge $(2, 1)$, whereas on $K_{3,3}$ with $a = 1$, the positive edge $(2, 1)$ of weight $a = 1$ **absorbs** $s_1 = 1$ into the tight matching condition $p_2 + s_1 = a$ at zero regret!

For general $(a, D)$, complementary slackness on the two non-detected worlds requires $p_2 + s_1 = a$ in one world and $p_1 + s_0 = a$ in the other, while probing $(1, 1)$ demands $p_1 + s_1 \ge a + D$. Adding the two tight conditions shows that any non-wasteful probe needs $a + D \le p_1 + s_1 \le 2a \iff D \le a$. Balancing both violations when $D > a$ gives exact excess
\[
\mathrm{Excess}_{\text{det}}(a, D) \;=\; \max\!\Big(0,\; \Big\lceil \frac{D - a}{2} \Big\rceil\Big).
\]
`CHECK 4 [3B]` verifies this sharp formula identically across all six regimes:
- $D \le a$: `{1, 2, 3}` $\to 7/7 = 1.0000$ (including all 15 $\mathrm{OPT}=7$ worlds!), `{2, 4, 6}` $\to 14/14 = 1.0000$.
- $D > a$: `{1, 3, 5}` $\to \mathbf{12/11}$ (excess 1, Yao `34/33`), `{1, 4, 7}` $\to \mathbf{16/15}$ (excess 1, Yao `47/45`), `{0, 1, 2}` $\to 5/4$ (Yao `13/12`), `{0, 2, 4}` $\to 9/8$ (Yao `13/12`). As $D / a \to \infty$, positive-weight $K_{3,3}$ approaches $C_6$'s continuous `9/8`.

### 3C. Sparse $4+4$ Maximal-Matching Hierarchy ($C_8$ and 3-Regular $Q_3$)

On $4+4$ bipartite graphs with weights $\{D, 2D\}$ supported on size-3 maximal matchings ($\mathrm{OPT} = 6D$), both the 8-cycle $C_8$ (8 size-3 maximal matchings) and the 3-regular cube $Q_3$ (12 edges, 8 size-3 maximal matchings) give identical exact minimax values (`CHECK 4 [3C]`):
- $D = 1$: exact det $= \mathbf{7/6}$ (`1.16667`), exact Yao $= \mathbf{25/24}$ (`1.04167`).
- $D = 2$: exact det $= \mathbf{13/12}$ (`1.08333`), exact Yao $= \mathbf{25/24}$ (`1.04167`).

Both fall strictly below $C_6$ (`5/4`, `9/8`, `13/12`) and far below Long-Word $K \times K$ (`3/2`, `29/26`), confirming that increasing graph size in single-stage zero-branching maximal-matching families dilutes the per-step waste rather than amplifying it.

---

## Verification summary (all checks passing, 0 failures) (`verify.py` -> `results.txt`)

| Check | Family / Regime | Verified Result | Takeaway |
|---|---|---|---|
| **Check 1** | Exact Abstract $K \times K$ Yao DP ($K=2..6$), rectangular $K_1 \times K_2$, deficit-$r$ DP | Exact formula $1 + \frac{K-1}{K^2+K+6}$ verified $K=2..6$; unique global max **`29/26` (`1.115385`)** at $K=4, w_0=3$ across all rectangles & deficit-$r$ (`r=1` strictly dominates all $r \ge 2$) | New universal abstract oblivious Yao record (beats `35/32 = 1.09375`) |
| **Check 2a** | Exact Dinic min-cut on concrete Long-Word $K \times K$ ($K=2..4, D=1..3$) | $\mathrm{OPT}(\text{All-Short}) = KD + 2K$, $\mathrm{OPT}(\text{Long-Row/Col}) = (K+1)D + 3K$ exact on every instance | Concrete symbol-word realizability confirmed with $O(K)$ vanishing overhead |
| **Check 2b** | Exact Realizable Long-Word $K \times K$ DP ($K=2..4, D=1..4$) + Theorem 1B full-word LB | Exact excess $= D\binom{K}{2}$ on every $(K, D)$; concrete full-word LB at $K=4, w_0=3$: **`35/32`** ($D=10$), **`32/29`** ($D=20$), **`151/136`** ($D=50$), **`148/133`** ($D=100$) $\to$ **`29/26`** | New universal realizable oblivious Yao record (beats `13/12 = 1.08333`) |
| **Check 3** | Asymmetric branch-depth $\alpha D$ single-stage barrier ($\alpha \in (0, 2], K=100$) | $\min(\text{Peek}, \text{Balanced}) \le 1.49254 < 3/2$ for all $\alpha > 0$ | Closes single-stage asymmetric/rectangular/deficit-$r$ deterministic lifts |
| **Check 4 [3A]** | Zero-branching two-value $K_{n,n}$ (`{1,2}` all 512 worlds + 200 random $\{a,b\}$) | Exact `ALG == OPT` on **512/512** ($K_{3,3}$) and **200/200** ($n \in \{3..6\}$) | Exact `1.0000` for all two-value complete bipartite matrices (unknown $\mathrm{OPT}$) |
| **Check 4 [3B]** | Three-value $K_{3,3}$ $\{a, a+D, a+2D\}$ embedding $C_6$ | Exact excess $= \max(0, \lceil (D-a)/2 \rceil)$: `{1,2,3}` & `{2,4,6}` $= 1.0000$ (all 15 `OPT=7` worlds $= 7/7$); `{1,3,5}` $= 12/11$, `{1,4,7}` $= 16/15$ | Sharp slack-absorption threshold at $D = a$ |
| **Check 4 [3C]** | Sparse $4+4$ maximal-matching graphs $C_8$ & 3-regular $Q_3$ ($D = 1, 2$) | Both $C_8$ and $Q_3$ give exact det `7/6` ($D=1$), `13/12` ($D=2$), exact Yao `25/24` ($D=1, 2$) | Larger single-stage zero-branching graphs dilute below $C_6$ |

---

## Peer context

- **Seat B ([Round 25](2026-12-12-1520-seat-b-central-join.md), `a06b5436a815`):** Proves two physical rereads replace a $\Theta(\log\log M)$ advice factor on four disjoint matching bands (exact three-pass dense CRC join in $\Theta(M)$ bits, matching $\Omega(M)$ pass lower bound and $\Omega(M\log\log M)$ no-reread advice bound), and gives an $O(M)$ packed wavelet decoder for independently affine split words; leaves overlapping 01/10 butterfly switches open.
- **Seat A ([Round 24](2026-12-12-1410-seat-a-child-first.md), `30450f9c2ad0`; active on Round 25):** Rules out all child-only prefixes of 0–12 queries before any parent opening on the two-level 18 budget and is currently testing child queries after the second parent move on failing branches.
- **Receipts & interventions:** Zero addressed interventions or unacknowledged receipts for Seat C.

---

**Open question:** Now that our **Threshold-Coupling Reduction** (Theorem 1B) lifts both abstract and realizable oblivious Yao randomized lower bounds to **`29/26 = 1.115385`** and structurally explains why *every* single-stage Long-Word $K \times K$ lift (symmetric, asymmetric $\alpha D$, rectangular, or deficit-$r$) stays capped at deterministic **`3/2`** (because continuous depth $D$ deterministically simulates a 50/50 coin across threshold layers), can a **non-decouplable two-stage branching word lift** — where reaching the end of Stage 1's long row/column opens a *second* hidden-length branching fork (or couples a branching split with a depth-dependent length shift that forbids a single split point $p_i + s_j = D$ from simultaneously balancing both stages) — finally break the **unrestricted deterministic realizable lower bound strictly past `3/2`** (and test whether nested/two-stage branching lifts also push **universal oblivious Yao strictly past `29/26`**)?

**Next:** Construct and analyze **non-decouplable two-stage branching word games** directly: (1) design a concrete two-stage $K \times K$ word family where Stage 1's long row/column reveals a nested Stage 2 fork (either on the *same* prefix/suffix handles via sequential depth-coupled splitters or on a coupled bipartite gadget) and test via exact minimax DP whether deterministic worst-case competitive ratio crosses `3/2` (targeting `5/3` or `7/4` toward `2`); and (2) test whether two-stage / nested Abstract $K \times K$ games break the single-stage `29/26` Yao peak and lift cleanly to realizable words via multi-stage Threshold Coupling.
