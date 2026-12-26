# Proofs, Counterexamples, and Exact Bounds

> **Correction, 24 December.** [The sharp common-order bound and
> checked replay](BOUND.md) supersede the sample, equality,
> Lean status and price notes below. The former distinct result
> came from c00 alone. The joined c00..c03 stream yields 1,446
> direct captures. On the original 233 + 229 blocks there are
> 196,436,696 equal adjacent word pairs across the four powers,
> with no reversals. The original STOPs stand within their scope.
> At the observed queue counts, two separately charged full maps
> require at least 14,373,214 intervals on Wikidata x1.

## Historical record

**Claim:** `permutation-product-discovery--psi-m-two-strand-closure-algebra`
**Mechanism:** `two-strand-band-composition-and-nonlit-quotient`
**Date:** 23 December 2026

All theorems below are verified exhaustively by `verify_theorems.py` (0 violations across
`alpha = 2, n = 2..7` and `alpha = 3, n = 2..6`: 1,341 columns, 134,100 equal-word pairs,
1,986 non-literal same-word pairs, 149,328 `FlatQ_lit` checks, 71,932 quotient cycles,
305,916 subadditivity checks) and on 462 real BWT blocks (233 benchmark Open Wikidata +
229 distinct Open-shaped Wikidata blocks: 0 violations across 196,370,306 equal-word pairs).

## Setup and Notation

Let $L : \mathrm{Fin}\,n \to \alpha$ be a BWT last column over a linearly ordered alphabet
$\alpha$. Let $\pi = \mathrm{LF}_L$ be the stable backward permutation and
$\Psi = \pi^{-1}$ the forward permutation, so that for every $x, y \in \mathrm{Fin}\,n$:
$$
\Psi(x) = y \iff F(x) = L(y) \text{ and } \mathrm{rank}_F(x) = \mathrm{rank}_L(y).
$$
In particular, $\Psi$ is strictly increasing on every $F$-bucket:
$F(x) = F(x') \land x < x' \implies \Psi(x) < \Psi(x')$.

Let $S \subseteq \mathrm{Fin}\,n$ be any nonempty subset of size $m = |S|$, listed in
strictly increasing order as $\mathrm{full} : \mathrm{Fin}\,m \hookrightarrow \mathrm{Fin}\,n$.
Let $\Psi_m : \mathrm{Perm}(\mathrm{Fin}\,m)$ be the first-return map of $\Psi$ on $S$,
with return time $\tau(k) \ge 1$ and return word
$$
w_m(k) = \big(L(\Psi(\mathrm{full}(k))),\; L(\Psi^2(\mathrm{full}(k))),\; \dots,\;
L(\Psi^{\tau(k)}(\mathrm{full}(k)))\big) \in \alpha^+.
$$
Write $F_S(k) = F(\mathrm{full}(k))$ and $L_S(y) = L(\mathrm{full}(y))$. Then:
- the first symbol of $w_m(k)$ is $L(\Psi(\mathrm{full}(k))) = F_S(k)$;
- the last symbol of $w_m(k)$ is $L(\Psi^{\tau(k)}(\mathrm{full}(k))) = L_S(\Psi_m(k))$.

For $j \ge 1$, define the $j$-step return word
$$
w_m^{(j)}(k) = w_m(k) \cdot w_m(\Psi_m(k)) \cdots w_m(\Psi_m^{j-1}(k)).
$$
Note that if $T = \sum_{i=0}^{j-1} \tau(\Psi_m^i(k))$, then $w_m^{(j)}(k)$ has length $T$
with $t$-th symbol $L(\Psi^t(\mathrm{full}(k)))$ for $1 \le t \le T$, and
$\mathrm{full}(\Psi_m^j(k)) = \Psi^T(\mathrm{full}(k))$.

Partition $\mathrm{Fin}\,m$ into:
- **Forward-literal:** $S_{\mathrm{lit}} = \{k : \tau(k) = 1\} = \{k : \Psi(\mathrm{full}(k)) \in S\}$,
- **Non-literal:** $S_{\mathrm{nl}} = \{k : \tau(k) \ge 2\} = \{k : \Psi(\mathrm{full}(k)) \notin S\}$,
- **Backward-literal:** $S_{\mathrm{bl}} = \{y : \mathrm{LF}(\mathrm{full}(y)) \in S\}$,
- **Backward-non-literal (exits):** $S_{\mathrm{bnl}} = \{y : \mathrm{LF}(\mathrm{full}(y)) \notin S\}$.

Define the two coordinate charts on $\mathrm{Fin}\,m$:
- **$\pi_F$ (row-index chart):** $k \mapsto k \in [0, m)$,
- **$\pi_L$ (terminating-$L$ queue-rank chart):** $y \mapsto (L_S(y), q(y))$ where
  $q(y) = |\{y' < y : L_S(y') = L_S(y)\}|$, inverted by $\mathrm{FlatQ}[b][q] = y$.

For any permutation $p$ on $\mathrm{Fin}\,m$:
- $D_1(p) = 1 + |\{k < m-1 : p(k+1) \ne p(k) + 1\}|$ (integer-consecutive pieces, $\pi_F \to \pi_F$),
- $D_2(p) = 1 + |\{k < m-1 : (L_S(p(k+1)), q(p(k+1))) \ne (L_S(p(k)), q(p(k)) + 1)\}|$
  (queue-rank-consecutive pieces, $\pi_F \to \pi_L$).

---

## Theorem 1 (Equal-Word Monotonicity; Generalizes `LiteralMonotone`)

**Statement.** For any $L : \mathrm{Fin}\,n \to \alpha$ ($\alpha$ linearly ordered), any
subset $S \subseteq \mathrm{Fin}\,n$, any $j \ge 1$, and any $k, k' \in \mathrm{Fin}\,m$:
$$
k < k' \;\land\; w_m^{(j)}(k) = w_m^{(j)}(k') \implies \Psi_m^j(k) < \Psi_m^j(k').
$$

**Proof.** Let $T = |w_m^{(j)}(k)| = |w_m^{(j)}(k')| \ge 1$, and write $c_t$ ($1 \le t \le T$)
for the $t$-th symbol of the common word. Set $x_t = \Psi^t(\mathrm{full}(k))$ and
$y_t = \Psi^t(\mathrm{full}(k'))$ for $0 \le t \le T$. We prove $x_t < y_t$ by induction on $t$.

- *Base ($t = 0$):* Since $\mathrm{full}$ is strictly increasing and $k < k'$,
  $x_0 = \mathrm{full}(k) < \mathrm{full}(k') = y_0$.
- *Step ($t \to t+1$, $0 \le t < T$):* For every $r \in \mathrm{Fin}\,n$,
  $F(r) = L(\Psi(r))$. Therefore
  $$
  F(x_t) = L(\Psi(x_t)) = L(x_{t+1}) = c_{t+1} = L(y_{t+1}) = L(\Psi(y_t)) = F(y_t).
  $$
  Because $x_t < y_t$ by the inductive hypothesis and $F(x_t) = F(y_t)$, strict
  monotonicity of $\Psi$ on each $F$-bucket gives $x_{t+1} = \Psi(x_t) < \Psi(y_t) = y_{t+1}$.

At $t = T$, we obtain $\mathrm{full}(\Psi_m^j(k)) = x_T < y_T = \mathrm{full}(\Psi_m^j(k'))$.
Because $\mathrm{full}$ is strictly increasing, $\Psi_m^j(k) < \Psi_m^j(k')$. $\blacksquare$

**Corollary 1a (`LiteralMonotone`).** Taking $j = 1$ and $k, k' \in S_{\mathrm{lit}}$ with
$F_S(k) = F_S(k')$ gives $w_m(k) = (F_S(k)) = (F_S(k')) = w_m(k')$, so $\Psi_m(k) < \Psi_m(k')$.

**Corollary 1b (Non-literal band monotonicity).** Taking $j = 1$ and $k, k' \in S_{\mathrm{nl}}$
with the same return word $w_m(k) = w_m(k')$ (in particular, any two rows in the same
sealed non-literal band of `Open`) gives $\Psi_m(k) < \Psi_m(k')$.

**Exactness check on real corpora.**
- Wikidata 233 Open: `0` violations across `74,077,376` equal-word pairs ($j \in \{1, 2, 4, 8\}$),
  and `0` descents across `4,590,533` same-$F$, both-non-literal, same-word pairs.
- Distinct 229 Open-shaped: `0` violations across `122,292,930` equal-word pairs ($j \in \{1, 2, 4, 8\}$),
  and `0` descents across `10,122,199` same-$F$, both-non-literal, same-word pairs.

---

## Theorem 2 (Chart-Crossing Subadditivity & Closure-Decay Bound)

**Statement.** For any two permutations $f, g$ on $\mathrm{Fin}\,m$ and any codomain
chart $(L_S, q)$ on $\mathrm{Fin}\,m$:
$$
D_2(f \circ g) \;\le\; D_1(g) + D_2(f) - 1, \qquad
D_1(f \circ g) \;\le\; D_1(g) + D_1(f) - 1.
$$
By induction, for every $j \ge 1$:
$$
D_2(\Psi_m^j) \;\le\; (j - 1)\,D_1(\Psi_m) + D_2(\Psi_m) - (j - 1).
$$

**Proof.** Let $B_1(g) = \{k < m-1 : g(k+1) \ne g(k) + 1\}$ and
$B_2(f) = \{y < m-1 : (L_S(f(y+1)), q(f(y+1))) \ne (L_S(f(y)), q(f(y)) + 1)\}$.
Take any $k \in \{0, \dots, m-2\}$ such that $k \notin B_1(g)$ and $g(k) \notin B_2(f)$.
Then $g(k+1) = g(k) + 1$, so
$$
(L_S(f(g(k+1))), q(f(g(k+1)))) = (L_S(f(g(k)+1)), q(f(g(k)+1))) = (L_S(f(g(k))), q(f(g(k))) + 1).
$$
Hence $k \notin B_2(f \circ g)$. Therefore
$$
B_2(f \circ g) \;\subseteq\; B_1(g) \;\cup\; g^{-1}(B_2(f)).
$$
Because $g$ is a bijection, $|g^{-1}(B_2(f))| = |B_2(f)|$ (up to whether $m-1 \in g(B_1(g)^c)$:
in fact if $g(k) = m-1$ then $g(k+1) \ne g(k) + 1$ so $k \in B_1(g)$ already!). Thus
$|B_2(f \circ g)| \le |B_1(g)| + |B_2(f)|$. Adding $1$ yields
$D_2(f \circ g) \le D_1(g) + D_2(f) - 1$. The proof for $D_1(f \circ g)$ is identical with
$B_1(f)$ in place of $B_2(f)$. $\blacksquare$

**Mechanism of closure decay (sharpness on real corpora).**
$\Psi_m$ is compact in the mixed chart $\pi_F \to \pi_L$ ($D_2(\Psi_m) = 2{,}566$/blk on Wikidata,
$4{,}399$/blk on distinct; $44.4$ and $44.9$ rows/piece), whereas the chart-change map
$\mathrm{id}_S : \pi_L \to \pi_F$ (i.e., `FlatQ`) has $D_1(\Psi_m) = 61{,}602$/blk (Wikidata)
and $109{,}936$/blk (distinct) breaks ($1.85$ and $1.80$ rows/piece). Composing once crosses
$\mathrm{id}_S$, snapping $D_2(\Psi_m^2)$ directly to $D_1(\Psi_m)$:
- Wikidata: $D_2(\Psi_m^2) = 62{,}082.8$ vs $D_1(\Psi_m) = 61{,}601.7$ (**$1.008\times$**),
  upper bound $64{,}167.0$ (**$96.8\%$** tight).
- Distinct: $D_2(\Psi_m^2) = 110{,}981.1$ vs $D_1(\Psi_m) = 109{,}935.8$ (**$1.010\times$**),
  upper bound $114{,}333.9$ (**$97.1\%$** tight).

---

## Theorem 3 (Exact `FlatQ_lit` Bijection — and Minimal Counterexample to Naive `FlatQ`)

**Statement.** For every byte $a \in \alpha$, $\Psi_m$ restricts to a strictly
order-preserving bijection between $S_{\mathrm{lit}} \cap F_S^{-1}(a)$ and
$S_{\mathrm{bl}} \cap L_S^{-1}(a)$. Writing $\mathrm{FlatQ}_{\mathrm{lit}}[a]$ for the
subsequence of $\mathrm{FlatQ}[a]$ obtained by deleting $S_{\mathrm{bnl}} \cap L_S^{-1}(a)$:
$$
\forall k \in S_{\mathrm{lit}} \cap F_S^{-1}(a):\quad
\Psi_m(k) = \mathrm{FlatQ}_{\mathrm{lit}}[a]\big[\mathrm{rank}_{S_{\mathrm{lit}}, F}(k)\big].
$$

**Proof.** For $k \in S_{\mathrm{lit}} \cap F_S^{-1}(a)$, $y = \Psi_m(k)$ satisfies
$\mathrm{full}(y) = \Psi(\mathrm{full}(k))$, so $L_S(y) = F_S(k) = a$ and
$\mathrm{LF}(\mathrm{full}(y)) = \mathrm{full}(k) \in S$, hence $y \in S_{\mathrm{bl}} \cap L_S^{-1}(a)$.
Conversely, for any $y \in S_{\mathrm{bl}} \cap L_S^{-1}(a)$, $x = \mathrm{LF}(\mathrm{full}(y)) \in S$
has $F(x) = L(\mathrm{full}(y)) = a$ and $\Psi(x) = \mathrm{full}(y) \in S$, so its index $k$ lies
in $S_{\mathrm{lit}} \cap F_S^{-1}(a)$ with $\Psi_m(k) = y$. Strict monotonicity holds by
Corollary 1a. A strictly increasing bijection between two finite sorted lists matches their
ranks identically. $\blacksquare$

**Why naive `FlatQ[a][rank_{S_lit, F}(k)]` fails.**
Because $\mathrm{FlatQ}[a]$ interleaves $S_{\mathrm{bl}}$ and $S_{\mathrm{bnl}}$ (exits of
non-literal edges ending in $a$). Smallest counterexample (`verify_theorems.py`):
- $L = (1, 0, 0)$, $S = \{1, 2\}$ ($\mathrm{full} = [1, 2]$), $F = (0, 0, 1)$, $\Psi = [1, 2, 0]$.
- $k = 0$ ($\mathrm{full}(0) = 1$, $F_S(0) = 0$) maps to $\Psi(1) = 2 \in S$ ($y = 1$), so $0 \in S_{\mathrm{lit}}$ and $\Psi_m(0) = 1$.
- $k = 1$ ($\mathrm{full}(1) = 2$, $F_S(1) = 1$) maps to $\Psi(2) = 0 \notin S \to 1 \in S$ ($y = 0$), so $1 \in S_{\mathrm{nl}}$ and $0 \in S_{\mathrm{bnl}}$ with $L_S(0) = 0$.
- $\mathrm{FlatQ}[0] = [0, 1]$ gives $\mathrm{FlatQ}[0][0] = 0 \ne 1 = \Psi_m(0)$, while $\mathrm{FlatQ}_{\mathrm{lit}}[0] = [1]$ gives $\mathrm{FlatQ}_{\mathrm{lit}}[0][0] = 1 = \Psi_m(0)$.

On real blocks, $S_{\mathrm{bnl}}$ is $18.42\%$ of $m$ (Wikidata, grouped into $729.6$ maximal runs/blk of mean length $28.79$) and $23.56\%$ of $m$ (distinct, $1{,}122.9$ runs/blk of mean length $41.42$).

---

## Sharp Counterexamples (Each Hypothesis of Theorem 1 is Necessary)

All three found by `verify_theorems.py` (exhaustive search):

1. **Same $F$-bucket, both non-literal, same terminating $L$-byte, different return words $\implies$ descent:**
   $L = (1, 0, 0, 0, 0)$, $S = \{1, 3\}$, $F_S = (0, 0)$, $w_m(0) = (0, 0)$, $w_m(1) = (0, 1, 0)$,
   both terminate with $L_S = 0$, yet $\Psi_m = [1, 0]$.
   (Real corpora: $48.93\%$ descend on Wikidata, $44.35\%$ on distinct — coin flip!)
2. **Same $F$-bucket, both enter the same thick strip at $t = 1$, different return words $\implies$ descent:**
   $L = (1, 0, 0, 0)$, $S = \{0, 2\}$, $F_S = (0, 0)$, $\Psi(0) = 1$ and $\Psi(2) = 3$ both lie in strip $[1, 4)$,
   words $(0, 0)$ vs $(0, 1)$, yet $\Psi_m = [1, 0]$.
3. **Same $F$-bucket, one return word is a strict prefix of the other $\implies$ descent:**
   $L = (1, 0, 0)$, $S = \{0, 1\}$, $F_S = (0, 0)$, words $(0)$ vs $(0, 1)$, yet $\Psi_m = [1, 0]$.
4. **Multi-cycle edge case for $\Psi_{S_{\mathrm{nl}}}$:**
   $L = (0, 1, 0, 1)$ has cycles $(0), (1, 2), (3)$. With $S = \{0, 1\}$, row $k=0$ is a pure-literal
   1-cycle $(0)$ that never enters $S_{\mathrm{nl}}$, so contracting $S_{\mathrm{lit}}$ drops
   pure-literal cycles unless the start row is explicitly retained in the quotient node set.
