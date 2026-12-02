# Mathematical Proofs: Multi-Sentinel $K$-Lane Labelled Interval-Exchange Elimination

This note proves the three exact invariants underlying `top3gram-multisentinel-induction` (`v5`), building on the labelled interval-exchange contract of `research/labelled-interval-contracts/` and the conjugated endpoint-induction construction of `top3gram-v4-endpoint-induction.md`.

## Setup

Let $\pi: [0, n) \to [0, n)$ be a finite bijection equipped with edge labels $\lambda: [0, n) \to \Sigma^*$ (for forward BWT $\text{FL}$, $\lambda(t) = c$ where $t \in F\text{-bucket}(c)$). Let $A \subseteq [0, n)$ be any nonempty anchor subset with $|A| = m$ and complement $B = [0, n) \setminus A$ of size $n - m$.

Let $\tau: [0, n) \to [0, n)$ be the order-preserving bijection sending $A$ onto $[0, m)$ and $B$ onto $[m, n)$. The conjugated bijection $\tilde{\pi} = \tau \circ \pi \circ \tau^{-1}$ with labels $\tilde{\lambda}(u) = \lambda(\tau^{-1}(u))$ is represented as a **labelled interval exchange** $(V, S_0, S_1, w, \omega)$:
- A finite set of band nodes $V$, each with positive integer width $w(v) \ge 1$ and word label $\omega(v) \in \Sigma^*$, with $\sum_{v \in V} w(v) = n$.
- Two total orders (stored as circular doubly linked lists) $S_0$ (domain / Side 0) and $S_1$ (codomain / Side 1) on $V$, defining domain intervals $I_0(v) = [\alpha_0(v), \alpha_0(v) + w(v))$ and codomain intervals $I_1(v) = [\alpha_1(v), \alpha_1(v) + w(v))$, where $\alpha_s(v) = \sum_{u <_s v} w(u)$.
- The represented bijection maps $\alpha_0(v) + \delta \mapsto \alpha_1(v) + \delta$ with emitted word $\omega(v)$ for every $v \in V$ and $0 \le \delta < w(v)$.

## Theorem 1 (Multi-Sentinel $K$-Lane Elimination Invariant)

Let $m = p_0 < p_1 < \dots < p_K = n$ be any strictly increasing partition of the complement interval $[m, n)$ into $K \ge 1$ nonempty regions $B_k = [p_{k-1}, p_k)$ of initial widths $r_k = p_k - p_{k-1} > 0$ ($k = 1, \dots, K$).

Refine $(V, S_0, S_1)$ by splitting every band whose Side-0 interval $I_0(v)$ or Side-1 interval $I_1(v)$ strictly contains any $p_k$ ($0 \le k < K$), and insert $K + 1$ zero-width sentinel nodes $s_0, s_1, \dots, s_K$ into both $S_0$ and $S_1$ at coordinates $p_0, p_1, \dots, p_K$ (with $s_K = \text{head/tail sentinel}$ closing the circular list after $p_K = n$ and before $0$). Define region $R_0 = (s_K, s_0)$ (initially $[0, m) = A$) and $R_k = (s_{k-1}, s_k)$ for $k = 1, \dots, K$, with current widths $W_s(R_k) = \sum_{v \in R_k^{(s)}} w(v)$ for $s \in \{0, 1\}$.

**Invariant $\mathcal{I}$:** At all times,
1. $W_0(R_0) = W_1(R_0) = m$, and for every $k \in \{1, \dots, K\}$, $W_0(R_k) = W_1(R_k) = r_k \ge 0$;
2. The current interval exchange represents the exact first-return map $\tilde{\pi}|_{D}$ on the remaining domain $D = [0, m) \cup \bigcup_{k=1}^K [p_{k-1}, p_{k-1} + r_k)$ (re-indexed compactly by omitting already-eliminated subintervals of $B$).

**Local Elimination Step at Sentinel $s_k$ (for any $k \in \{1, \dots, K\}$ with $r_k > 0$):**
Since $r_k > 0$, both $x = \text{prev}_0(s_k)$ and $y = \text{prev}_1(s_k)$ are real band nodes in $R_k^{(0)}$ and $R_k^{(1)}$ respectively, with $1 \le w(x) \le r_k$ and $1 \le w(y) \le r_k$, and their right endpoints coincide at the same coordinate $q_k = \alpha_0(s_k) = \alpha_1(s_k)$ in the remaining domain. Let $w_* = \min(w(x), w(y))$ and set $r_k \leftarrow r_k - w_*$:
- **Case 1 ($x = y$, self-loop on $[q_k - w_*, q_k)$):** Remove $x$ from both $S_0$ and $S_1$.
  - $W_0(R_k)$ and $W_1(R_k)$ each decrease by $w(x) = w_*$; no other region changes.
  - Every point in $[q_k - w_*, q_k)$ forms a closed cycle wholly inside $B$, so removing it leaves $\tilde{\pi}|_{D \setminus [q_k - w_*, q_k)}$ unchanged.
- **Case 2 ($x \ne y$ and $w(x) \le w(y)$):** Set $\omega(x) \leftarrow \omega(y) \cdot \omega(x)$, remove $x$ from $S_0$ (before $s_k$) and insert $x$ immediately after $y$ in $S_0$. If $w(x) = w(y)$, remove $y$ from $S_0$ and $S_1$; otherwise set $w(y) \leftarrow w(y) - w(x)$.
  - **Side 0:** Region $R_k$ loses $x$ of width $w_*$ ($W_0(R_k) \leftarrow W_0(R_k) - w_*$). Let $R_j$ ($j \in \{0, \dots, K\}$) be the Side-0 region containing $y$. Because $x$ is inserted immediately after $y$ (strictly inside $R_j$, never crossing any sentinel), the combined width of $y$ and $x$ inside $R_j$ is $(w(y) - w_*) + w_* = w(y)$ (or $0 + w_* = w(y)$ when $w(x) = w(y)$). Thus $W_0(R_j)$ is **unchanged** for every $j \ne k$ (and if $j = k$, the net change in $R_k$ is $-w_* + (w(y) - w_* + w_* - w(y)) = -w_*$).
  - **Side 1:** Only $y \in R_k^{(1)}$ shrinks by $w_*$ (or is removed when $w(x) = w(y)$); $x$ keeps its position and width in $S_1$. Thus $W_1(R_k)$ decreases by $w_*$ and $W_1(R_j)$ is **unchanged** for every $j \ne k$.
  - **Semantic exactness:** On $I_0(y)$'s suffix of length $w_*$, $\tilde{\pi}$ mapped into $[q_k - w_*, q_k) = I_0(x)$ emitting $\omega(y)$, and then $x$ mapped $[q_k - w_*, q_k)$ onto $I_1(x)$ emitting $\omega(x)$. Composing removes $[q_k - w_*, q_k)$ and replaces that suffix of $y$ with $x$ mapping directly to $I_1(x)$ emitting $\omega(y) \cdot \omega(x)$.
- **Case 3 ($x \ne y$ and $w(x) > w(y)$):** Symmetrically, set $\omega(y) \leftarrow \omega(y) \cdot \omega(x)$, remove $y$ from $S_1$ (before $s_k$) and insert $y$ immediately after $x$ in $S_1$, and set $w(x) \leftarrow w(x) - w(y)$.
  - **Side 0:** Only $x \in R_k^{(0)}$ shrinks by $w_*$; no other region changes.
  - **Side 1:** Region $R_k$ loses $y$ of width $w_*$, while in $x$'s Side-1 region $R_{j'}$ the pair $(x, y)$ retains width $(w(x) - w_*) + w_* = w(x)$, leaving $W_1(R_{j'})$ unchanged for all $j' \ne k$ (and net $-w_*$ if $j' = k$).
- **Spiral Contraction at $s_k$:** If $x \ne y$, $w(x) > 2 w(y)$, and $\text{prev}_1(y) = x$, then $x$ lies immediately left of $y$ in $R_k^{(1)}$, so $w(x) + w(y) \le r_k$. Letting $q = \lfloor (w(x) - 1) / w(y) \rfloor \ge 2$, we have $q \cdot w(y) < w(x) < r_k$. Applying Case 3 $q$ times consecutively is algebraically identical to replacing $\omega(y) \leftarrow \omega(y) \cdot \omega(x)^q$, $w(x) \leftarrow w(x) - q \cdot w(y)$, and $r_k \leftarrow r_k - q \cdot w(y)$, removing $q \cdot w(y)$ strictly from $R_k$ on both sides while preserving $\mathcal{I}$. The symmetric case ($w(y) > 2 w(x)$ and $\text{prev}_0(x) = y$) is identical.
- **Sentinel Retirement:** When $r_k = 0$, $W_0(R_k) = W_1(R_k) = 0$ implies $\text{prev}_0(s_k) = s_{k-1}$ and $\text{prev}_1(s_k) = s_{k-1}$ (empty region), so unlinking $s_k$ from both $S_0$ and $S_1$ preserves $\mathcal{I}$ and merges the empty interval cleanly.

**Termination and Uniqueness:** Every step strictly decreases $\sum_{k=1}^K r_k \ge 0$ by at least $1$. When $\sum r_k = 0$, all $K$ regions $B_1, \dots, B_K$ are eliminated, $s_1, \dots, s_K$ have collapsed onto $s_0$, and the surviving nodes in $R_0$ represent the unique exact first-return map $\tilde{\pi}|_{[0, m)} = \tau \circ (\pi|_A) \circ \tau^{-1}$ in exact ascending coordinate order on both $S_0$ and $S_1$. $\blacksquare$

**Algorithmic Consequence (Hardware MLP):** Because any interleaving of active sentinels $k \in \{1, \dots, K\}$ preserves $\mathcal{I}$, executing $K$ active sentinels in round-robin order (`k = 0, 1, ..., K-1`) exposes $K$ independent pointer-chase chains (`(x_k, y_k)`) to the CPU's out-of-order memory subsystem without changing exactness or requiring conflict detection between lanes.

## Theorem 2 (Width Monotonicity and `u16` Width Closure)

In every case of Theorem 1 (Cases 1, 2, 3, and Spiral Contraction), no node's width ever increases: every modified node either is removed or receives a strictly smaller positive width $w(x) - w_* < w(x)$ or $w(y) - w_* < w(y)$.

**Corollary:** If every initial maximal $L$-run has width $w \le 65\,535$ (in particular whenever $\max_j w_j \le \text{CERTIFIED\_WIDTH} = 32\,768$), then every node width at every point of the elimination lies in $[1, 65\,535]$ and is represented losslessly in `u16` (`2 B/node`), cutting width storage by 50% and eliminating wide-width conversions. $\blacksquare$

## Theorem 3 (F-Bucket Order Invariance under Anchor Conjugation)

For `top_3gram_flat_c32_1lane`, the anchor interval $[l_3, r_3)$ is the contiguous $F$-interval of a single 3-gram $c_0 c_1 c_2$, hence $[l_3, r_3) \subseteq F\text{-bucket}(c_0)$. Together with the singleton $\{ \text{orig\_ptr} \}$, at most two of the 256 $F$-buckets contain any interior boundary of $A$. Every other $F$-bucket $c$ lies wholly in $B$ with its maximal $L$-runs appearing in unchanged relative order in $S_0$.

**Corollary:** Within the initial Side-0 SoA array `links0: Vec<[u16; 2]>`, linking runs by $F$-bucket touches only `4 B/node` (`~253 KiB` for 65k Wikidata runs, fitting in 256 KiB L2) independently of `words: Vec<u64>`, and cutting at $K - 1$ interior sentinel coordinates $p_1, \dots, p_{K-1}$ requires at most $2(K - 1)$ node splits across both sides. $\blacksquare$
