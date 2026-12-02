# Mathematical Proofs, Obstructions & Literature Audit: Latent Transport Geometry of the Inverse BWT

This document records the exact mathematical foundations, proofs, adversarial witnesses, and literature provenance for the `transport-geometry` investigation (`permutation-constructor-golf`, `research/permutation-constructor-probes/transport-geometry/`). Every theorem below is independently verified by exhaustive finite checks in [`verify_theorems.py`](verify_theorems.py) and Rust property tests (`cargo test --release`).

---

## 1. Setup, Notation & Orientation

Let $\Sigma$ be a finite totally ordered alphabet (e.g. $\{0, \dots, 255\}$) and let $L \in \Sigma^n$ ($n \ge 1$) be an **arbitrary** finite array (no single-cycle or valid-BWT assumption is required). Define:

- Cumulative counts $C[c] := |\{ i \in [0, n) : L[i] < c \}|$ for $c \in \Sigma$, and $C[\text{end}] := n$.
- Sorted first column $F \in \Sigma^n$ with $F[x] = c \iff C[c] \le x < C[c+1]$.
- Prefix rank $\operatorname{rank}_c(L, t) := |\{ i \in [0, t) : L[i] = c \}|$ for $t \in \{0, 1, \dots, n\}$.
- **LF bijection** $\text{LF} : [0, n) \to [0, n)$ by $\text{LF}(y) := C[L[y]] + \operatorname{rank}_{L[y]}(L, y)$.
- **Forward navigation permutation** $p := \text{FL} = \text{LF}^{-1} : [0, n) \to [0, n)$. By definition, $F[\text{LF}(y)] = L[y]$, hence $F[x] = L[p(x)]$.
- **Forward emitted $k$-word** $W_k(x) := F[x]\, F[p(x)] \cdots F[p^{k-1}(x)] \in \Sigma^k$ ($k \ge 0$, with $W_0(x) = \varepsilon$), and its source set $I(w) := \{ x \in [0, n) : W_k(x) = w \}$.
- **FM boundary transformation** $T_c : \{0, \dots, n\} \to \{0, \dots, n\}$ by $T_c(t) := C[c] + \operatorname{rank}_c(L, t)$. For $w = c_1 c_2 \cdots c_k \in \Sigma^k$, define $T_\varepsilon(t) := t$ and
  $$T_w := T_{c_1} \circ T_{c_2} \circ \cdots \circ T_{c_k}.$$
  Note the composition order: $T_{c_k}$ acts first on the destination coordinate $t$, and $T_{c_1}$ acts last.

---

## 2. Theorem 1 — Arbitrary-$L$ FM Boundary Transport Identity & Affine Certificate

**Theorem 1.** *Let $L \in \Sigma^n$ be any finite array over ordered $\Sigma$ (allowing multiple cycles, fixed points, periodic orbits, and arbitrary $k \ge 0$ including $k > n$). For every word $w \in \Sigma^k$ and every half-open destination interval $[a, b) \subseteq [0, n)$ ($0 \le a \le b \le n$):*

1. **(Preimage-interval identity)** $\{ x \in [0, n) : W_k(x) = w \land p^k(x) \in [a, b) \} = [T_w(a), T_w(b))$.
2. **(Strict order preservation)** $I(w) = [T_w(0), T_w(n))$ is contiguous and $p^k|_{I(w)} : I(w) \to p^k(I(w))$ is strictly increasing.
3. **(Step-function derivative)** For every $t \in [0, n)$,
   $$T_w(t+1) - T_w(t) = \mathbf{1}[t \in p^k(I(w))] = \mathbf{1}\!\left[(L[\text{LF}^{k-1}(t)], \dots, L[\text{LF}(t)], L[t]) = w\right] \in \{0, 1\}.$$
4. **(Necessary and sufficient empty / affine certificates)** Always $0 \le T_w(b) - T_w(a) \le b - a$. Moreover:
   - $T_w(b) - T_w(a) = 0 \iff \{ x \in I(w) : p^k(x) \in [a, b) \} = \emptyset$;
   - $T_w(b) - T_w(a) = b - a \iff \forall j \in [0, b - a),\; W_k(T_w(a) + j) = w \land p^k(T_w(a) + j) = a + j$,
     so $[T_w(a), T_w(b))$ maps rigidly onto $[a, b)$ by the single translation $\Delta = a - T_w(a)$ emitting $w$.

**Proof.** By induction on $k$:
- *Base $k = 0$:* $w = \varepsilon$, $T_\varepsilon(t) = t$, $p^0 = \text{id}$, $W_0(x) = \varepsilon$; (1)–(2) hold trivially.
- *Step $k - 1 \to k$:* Write $w = c u$ with $c \in \Sigma$, $u \in \Sigma^{k-1}$. For any $x \in [0, n)$,
  $$W_k(x) = c u \land p^k(x) \in [a, b) \iff F[x] = c \land W_{k-1}(p(x)) = u \land p^{k-1}(p(x)) \in [a, b).$$
  By the inductive hypothesis applied to $u$ and $[a, b)$, this is equivalent to $F[x] = c \land p(x) \in [T_u(a), T_u(b))$.
  Setting $y = p(x)$ (so $x = \text{LF}(y)$ and $F[x] = L[y]$), $\text{LF}$ is strictly increasing on $L^{-1}(c)$ and maps $\{ y \in [a', b') : L[y] = c \}$ bijectively onto $[C[c] + \operatorname{rank}_c(L, a'),\; C[c] + \operatorname{rank}_c(L, b')) = [T_c(a'), T_c(b'))$. Substituting $[a', b') = [T_u(a), T_u(b))$ gives $[T_c(T_u(a)), T_c(T_u(b))) = [T_w(a), T_w(b))$, proving (1).
  Strict monotonicity (2) follows because $p|_{F\text{-bucket}(c)}$ is strictly increasing and $p^{k-1}|_{I(u)}$ is strictly increasing by IH.
- *Part (3):* Apply (1) to $[a, b) = [t, t+1)$: $T_w(t+1) - T_w(t) = |\{ x \in I(w) : p^k(x) = t \}| = \mathbf{1}[t \in p^k(I(w))]$ since $p^k$ is a bijection.
- *Part (4):* Summing (3) over $t \in [a, b)$ yields $0 \le T_w(b) - T_w(a) \le b - a$, with equality at $0$ iff no $t \in [a, b)$ lies in $p^k(I(w))$ and equality at $b - a$ iff every $t \in [a, b)$ lies in $p^k(I(w))$. Since $p^k|_{[T_w(a), T_w(b))}$ is a strictly increasing bijection onto $[a, b)$, the unique strictly increasing bijection between two integer intervals of equal cardinality is the translation $T_w(a) + j \mapsto a + j$. $\square$

**Precise assumptions (each independently falsified in `verify_theorems.py`):**
1. Stable ranking in $\text{LF}$ (reversing equal-symbol ties breaks order preservation).
2. Left-to-right forward emission $F[x]$ before stepping to $p(x) = \text{FL}(x)$ (emitting $L[x]$ breaks $F[\text{LF}(y)] = L[y]$).
3. Composition order $T_{c_1} \circ \cdots \circ T_{c_k}$ (reversing to $T_{c_k} \circ \cdots \circ T_{c_1}$ fails on non-palindromic words, e.g. $L = [1, 0, 0, 1]$, $w = 01$).
4. **No BWT validity or single-cycle assumption is needed:** the theorem holds identically on all periodic, multicycle, fixed-point, and arbitrary $L \in \Sigma^n$, and for all $k \ge 0$ (even $k > n$).

---

## 3. Theorems 2 & 3 — Zero-Coalesce Run-Space Weiner-Tree Transport Induction

Let $S(w) = \{ (s_j, d_j, \ell_j) \}_{j=1}^{m(w)}$ be the ordered list of **maximal affine transport segments** of $p^k|_{I(w)}$ (maximal contiguous subintervals $[s_j, s_j + \ell_j) \subseteq I(w)$ mapped rigidly to $[d_j, d_j + \ell_j)$). By Theorem 1(2), the source intervals $\{[s_j, s_j + \ell_j)\}$ partition $I(w)$ contiguously ($s_1 = T_w(0)$, $s_{j+1} = s_j + \ell_j$), and the destination intervals satisfy strict positive gaps $d_{j+1} > d_j + \ell_j$. Define the **transport compressibility** of $w$ as
$$\kappa_{\text{trans}}(w) := \frac{|I(w)|}{m(w)} \in [1, |I(w)|].$$

Let $R_0, \dots, R_{r-1}$ be the maximal runs of $L$, where $R_i = [u_i, u_i + w_i)$ has constant byte $c_i$ and maps under $\text{LF}$ to $[v_i, v_i + w_i) \subseteq F\text{-bucket}(c_i)$. For any word $u$, let $r(I(u))$ denote the number of maximal $L$-runs overlapping $I(u)$.

**Theorem 2 & 3 (Zero-Coalesce Suffix-Shared Run-Space Induction & Conservation).**
*Form the common refinement of the two partitions of $I(u)$ given by $S(u)$ and the $r(I(u))$ overlapping $L$-runs. For each nonempty intersection piece $[x_0, x_1) \subseteq [s_j, s_j + \ell_j) \cap [u_i, u_i + w_i)$ (run byte $c = c_i$), emit $(v_i + (x_0 - u_i),\; d_j + (x_0 - s_j),\; x_1 - x_0)$ to bucket $c$. Then:*

1. **(Exactness & zero coalescing)** Each bucket $c$ is **already** the exact maximal affine transport decomposition $S(c \cdot u)$, in sorted order, with **zero** coalescable adjacent pieces.
2. **(Exact conservation identity)**
   $$\sum_{c \in \Sigma} m(c \cdot u) = m(u) + r(I(u)) - 1 - c_{\text{coinc}}(u),$$
   where $c_{\text{coinc}}(u)$ counts interior breakpoints shared by $S(u)$ and the $L$-run partition inside $I(u)$.
3. **(Output-sensitive joint cost)** Computing $\{S(c \cdot u) : c \in \Sigma\}$ jointly takes $O(m(u) + r(I(u)))$ time — independent of $|I(u)|$, with zero rank queries, zero sorting, and zero row walks — and `src_lo` is redundant (`CompactSeg = (dst_lo, len)` = 8 B/segment).
4. **(Global $k$-step fragmentation bound)** Across all words of length $k$,
   $$r_k(L) := \sum_{w \in \Sigma^k} m(w) = 1 + |\{ t \in [1, n) : \text{back}_k(t) \ne \text{back}_k(t-1) \}| \le \min(n,\; 1 + k(r - 1)),$$
   tight on the single-defect rotation $L = [1, 0, \dots, 0]$ where $r = 2$ and $r_k(L) = \min(n, k + 1)$ (Family D).

**Proof.** For any $x \in [x_0, x_1) \subseteq [s_j, s_j + \ell_j) \cap [u_i, u_i + w_i)$, setting $x' = \text{LF}(x) = v_i + (x - u_i)$ gives $F[x'] = L[x] = c$, $p(x') = x$, hence $W_{k+1}(x') = c \cdot u$ and $p^{k+1}(x') = p^k(x) = d_j + (x - s_j)$. Thus every piece is an affine transport segment of $c \cdot u$ and they partition $I(c \cdot u)$ in increasing order.

To prove **zero coalescing**, consider two consecutive emitted pieces for the same byte $c$: $[x_0, x_1) \subseteq S_j \cap R_i$ and $[x_2, x_3) \subseteq S_{j'} \cap R_{i'}$ with $x_1 \le x_2$.
- If $j' = j$ (same segment of $S(u)$), then $R_i \ne R_{i'}$ cannot touch (two adjacent maximal $L$-runs cannot have the same byte $c$), so $x_2 > x_1$, giving destination gap $(d_j + x_2 - s_j) - (d_j + x_1 - s_j) = x_2 - x_1 > 0$.
- If $j' > j$, then by maximality of $S(u)$ we have $d_{j'} > d_j + \ell_j$, so destination end $d_j + (x_1 - s_j) \le d_j + \ell_j < d_{j'} \le d_{j'} + (x_2 - s_{j'})$, again a strictly positive gap.

Hence no two consecutive pieces for $c$ can ever coalesce. Part (2) follows directly from counting the refined intervals of two partitions of $I(u)$ with $m(u) - 1$ and $r(I(u)) - 1$ interior cuts sharing $c_{\text{coinc}}(u)$ cuts. Part (4) follows by observing that $\text{back}_k(t) \ne \text{back}_k(t-1)$ implies $\text{LF}^j(t)$ is an $L$-run start for the smallest $j \in \{0, \dots, k-1\}$ where $\text{back}_{j+1}$ differs, charging at most $r - 1$ new breaks per step. $\square$

---

## 4. Theorem 4 & Theorem 6 — Adjoint Backward-LF Transport & Monotone Anytime Layering

**Theorem 4 (Adjoint Backward-LF Recurrence).** *Define $D_0[y] = y$ and $D_k[x] = p^k(x)$. For every $y \in [0, n)$ and every $k \ge 1$:*
$$D_k[\text{LF}(y)] = D_{k-1}[y], \qquad W_k(\text{LF}(y)) = L[y] \cdot W_{k-1}(y).$$
*Therefore, sweeping $y = 0, \dots, n - 1$ sequentially computes $D_k$ from $D_{k-1}$ in one sequential read of $(L, D_{k-1})$ and 256 sequential bucket-write cursors `bpos[c]++`, with zero random `FL` lookups.*

**Proof.** Since $p = \text{LF}^{-1}$, $p^k(\text{LF}(y)) = p^{k-1}(p(\text{LF}(y))) = p^{k-1}(y)$, and $F[\text{LF}(y)] = L[y]$. $\square$

**Theorem 6 (Monotone Anytime Layered Adjoint Construction).** *If `base[x]` is initialized at depth $1$ (`(F[x] << 20) | p(x)`) and, at increasing depths $k = 2, 3, \dots, K_{\max}$, each selected depth-$k$ word $w = c \cdot u$ overwrites `base[LF(y)] = (wid << 20) | D_{k-1}[y]` during the sweep over $I(u)$, then:*
1. *Every overwrite strictly increases the shortcut length at that row ($k > k'$), eliminating `assigned_len` tracking and separate patch passes.*
2. *Stopping at any intermediate depth $k$ (or after any single word) leaves a 100% exact `HybridProduct` (by `#2257` Theorem 1).*

---

## 5. Theorem 5 — Query-Driven FM Binary-Splitting Bound & Dense-Regime Obstruction

**Theorem 5.** *Discovering $S(w)$ top-down via recursive binary splitting on $[0, n)$ using only $T_w(t)$ (`empty` iff $T_w(b) - T_w(a) = 0$; `full affine` iff $T_w(b) - T_w(a) = b - a$) makes*
$$2 \le Q_{\text{FM}}(w) \le 2 + 2 m(w) \lceil \log_2 n \rceil$$
*evaluations of $T_w$, i.e. $O(k \cdot m(w) \log(n / m(w)))$ rank queries.*

**Proof.** An internal binary-tree interval $[a, b)$ is split iff $0 < T_w(b) - T_w(a) < b - a$, which happens only if $[a, b)$ contains at least one of the $\le 2 m(w)$ endpoints of the $m(w)$ maximal destination intervals of $p^k(I(w))$. Each endpoint lies in at most $\lceil \log_2 n \rceil$ intervals of the binary tree, bounding internal splits by $2 m(w) \lceil \log_2 n \rceil$ plus 2 root evaluations $T_w(0), T_w(n)$. $\square$

**Dense-regime obstruction:** Query-driven FM splitting reduces operation count below naive $k \cdot |I(w)|$ row chasing only when $\kappa_{\text{trans}}(w) = |I(w)| / m(w) \gtrsim 2 \log_2(n / m(w)) \cdot (t_{\text{rank}} / t_{\text{FL}}) \approx 24\text{--}30$ (even assuming $t_{\text{rank}} = t_{\text{FL}}$ and ignoring rank-index build!). On real dense BWTs (`docs_md`, `src_rs`, `repo_json`), Stage 0 measures $\kappa_{\text{trans}}(W) \in [1.64, 2.68]$, forcing `165M–325M` rank queries vs `55M–75M` `FL` hops (`2.3x–4.3x` **more** operations before charging rank-index construction).

**Adversarial single-cycle BWT separation witnesses (constructed & verified in `verify_theorems.py`):**
- **Family A:** Valid single-cycle BWT ($n = 513$) where word `w = [1]` has `occ = 32` yet `m(w) = 32` ($\kappa_{\text{trans}} = 1.0$, zero transport compressibility).
- **Family B:** Valid single-cycle BWT ($n = 1025$) with high global run ratio `r/n = 0.639` (`r = 655`), yet frequent word `w = [1, 2, 3]` has `occ = 64` and `m(w) = 1` ($\kappa_{\text{trans}} = 64.0$) — proving transport compressibility is a **local word property**, not determined by global $r/n$.
- **Family C:** Valid single-cycle BWT ($n = 1985$) containing both a short cheap word `w_short = [1, 2]` (`occ = 64, m = 1, kappa = 64.0`) and a longer expensive word `w_long = [4, 5, 6, 7]` (`occ = 64, m = 64, kappa = 1.0`).
- **Family D:** Single-defect rotation ($n = 32, r = 2$) attaining $r_k(L) = \min(n, 1 + k(r - 1))$ with equality for every $k = 1..33$.

---

## 6. Theorem 7 — Predecessor-Guarded Bit-31 Sentinel Multi-Lane Stitching

**Theorem 7.** *Let `base[0..n]` ($n < 2^{20}$) encode a valid variable-length shortcut map of maximum word length $K_{\max} \le 15$ with dictionary size $D \le 2048$ (11-bit `wid`, leaving bit 31 free). Pick $M$ distinct starts $s_j = p^{K_{\max}}(r_j)$ with $r_0 = \text{orig\_ptr}$ and $r_1, \dots, r_{M-1}$ pseudo-random rows; revert all $K_{\max}$ immediate predecessors $\{r_j, p(r_j), \dots, p^{K_{\max}-1}(r_j)\}$ of every kept $s_j$ to 1-byte literals; save `orig_entries[j] = base[s_j]`, and write `base[s_j] = (1 << 31) | j`. Then:*
1. *No shortcut step (including step 0 from any $s_i$) can jump over any sentinel $s_j$.*
2. *Every lane terminates unconditionally in at most its cycle length $P_j \le n$ (handling arbitrary multicycle, periodic, and fixed-point permutations, including $P \nmid n$), with setup cost $O(M \cdot K_{\max})$ (`< 5 us`), zero offline orbit walk, and zero stop bitmap.*

**Proof.** Any step from row $x$ of length $\ell \in [1, K_{\max}]$ that skips strictly past $s_j$ requires $s_j = p^t(x)$ for some $1 \le t < \ell \le K_{\max}$, so $x = p^{-t}(s_j) = p^{K_{\max}-t}(r_j)$ (uniquely, since $p$ is a bijection). Because every row in $\{r_j, \dots, p^{K_{\max}-1}(r_j)\}$ was reverted to a 1-byte literal *before* saving `orig_entries`, $\ell(x) = 1$, contradicting $t < \ell$. Thus every lane starting at $s_j$ lands exactly on the next sentinel $s_{\text{next}(j)}$ along its cycle. Tracing `0 -> next(0) -> ... -> 0` reconstructs the exact period $P$ of `orig_ptr`'s cycle (shifted by the saved $K_{\max}$-byte prefix/suffix from `orig_ptr` to $s_0$), which repeats from the left to length $n$. The identical proof holds in backward-$\text{LF}$ orientation by replacing $p$ with $\text{LF}$. $\square$

---

## 7. Theorem 8 — Forward-Scatter vs Backward-Gather Adjoint Duality & Hot-42 Closed Form

**Theorem 8.** *In backward-$\text{LF}$ coordinates, define $B_1[y] = \text{LF}(y)$ and $B_k[y] = B_{k-1}[\text{LF}(y)]$, emitting $(L[y], L[\text{LF}(y)], \dots, L[\text{LF}^{k-1}(y)])$ in reverse text order. Then:*
1. *$B_1$ is computed in 1 sequential read ($L$) and 1 sequential write ($B_1$) — zero scatter.*
2. *$B_k$ is computed from $B_{k-1}$ in 256 sequential read streams (`B_{k-1}[bpos[L[y]]++]`) and 1 single sequential write stream (`B_k[0..n]`), eliminating forward-$\text{FL}$'s 256 write-allocate scatter streams.*
3. *Choosing the top $H \le 42$ most frequent bytes directly from `counts[0..256]` ($O(256)$, $\sim 1\,\mu\text{s}$) yields a closed-form 2-gram dictionary of $H^2 \le 1764 < 1792$ entries packed in `4 B/slot` (`8 KiB` L1d-resident `dict_u32`) with zero 2-gram counting pass and zero `128 KiB` LUT.*

---

## 8. Prior Literature Audit: Established Mathematics vs New Results

| Component | Prior Literature (Established) | What Is Distinct / New Here |
|---|---|---|
| $T_c(t) = C[c] + \operatorname{rank}_c(L, t)$ & backward search $I(c \cdot u) = [T_c(L_u), T_c(R_u))$ | **Ferragina & Manzini (2000, 2005)** FM-index; **Mäkinen & Navarro (2005)** RLBWT | Exact necessary & sufficient **affine transport certificate** $T_w(b) - T_w(a) = b - a$ and step-derivative $\mathbf{1}[t \in p^k(I(w))]$ over arbitrary multicycle $L$ (Theorem 1), plus exact query-splitting obstruction on dense BWTs (Theorem 5). |
| Arbitrary-$L$ multicycle bijection | **Gessel & Reutenauer (1993)**; **Mantaci et al. (2007)** eBWT | Direct verification that Theorems 1–8 require zero BWT-validity or single-cycle assumptions, with explicit $P \nmid n$ backward-walk handling. |
| Left-extension Weiner link tree $I(u) \to \{I(c \cdot u)\}$ | **Belazzougui, Cunial, Kärkkäinen & Mäkinen (2013, 2020)** | Carrying the **exact maximal affine destination partition $S(u)$** through the Weiner tree in $O(m(u) + r(I(u)))$ with proved **zero post-hoc coalescing** and exact conservation $\sum_c m(c \cdot u) = m(u) + r(I(u)) - 1 - c_{\text{coinc}}(u)$ (Theorems 2–3). |
| Piecewise-affine run representation of LF/FL | **Gagie, Navarro & Prezza (2020)** r-index; **Nishimoto & Tabei (2021)** Move Structure; **Keane (1975) / Rauzy (1979) / Veech (1982)** IETs | Exact multi-step fragmentation $r_k(L) = \sum_{|w|=k} m(w) \le \min(n, 1 + k(r-1))$, empirical sublinear real-BWT law ($r_8/r_1 \approx 2.0\text{--}2.7$), and empirical Open-vs-dense crossover between run-space Weiner (Theorem 3) and row-space adjoint transport (Theorem 4). |
| Multi-chain BWT inversion & $LF^2$ super-alphabet | **Kärkkäinen, Kempa & Puglisi (DCC 2012)** (*Slashing the Time for BWT Inversion*: fixed $k=2$ $LF^2$ table in $8n$ bytes, random-start multi-chain) | Variable-depth selective shortcuts packed in **`4n` bytes** (`UnifiedTagFl16` + `8 KiB` `dict_u32`) via backward-gather adjoint duality + Hot-42 closed-form dictionary (Theorem 8) and predecessor-guarded bit-31 sentinel online stitching for variable-length shortcuts (Theorem 7). |
| Return words & left-/right-special factors | **Durand (1998)**; **Vuillon (2001)** symbolic dynamics | Separation of content repetition $|I(w)|$, global run count $r(L)$, and **word transport compressibility** $\kappa_{\text{trans}}(w) = |I(w)|/m(w)$ via valid single-cycle BWT families A–C, and empirical regime dichotomy of transport-aware word selection (`wikidata` $5\times$ $\kappa$ boost vs dense coverage collapse). |
