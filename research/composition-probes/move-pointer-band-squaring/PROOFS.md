# Mathematical Proofs: Zero-Sort Dual-Order Run-Space Squaring, Direct Move Pointers, Predecessor-Guarded Multi-Lane Stitching, and Width-Gated Adaptive Squaring

## Setting & Conventions

Let $L \in \Sigma^n$ ($n \ge 1$, $\Sigma = \{0, \dots, 255\}$) be any finite byte array (no valid-BWT, single-cycle, or primitive assumption). Define bucket starts $C[c] = |\{i \in [0, n) : L[i] < c\}|$ and the stable backward LF-mapping:
$$\mathrm{LF}(i) = C[L[i]] + |\{j \in [0, i) : L[j] = L[i]\}| \quad (i \in [0, n)).$$
$\mathrm{LF}$ is a bijection on $[0, n)$. Under `mibz2::bwt::walk_back` from primary index `orig_ptr` $\in [0, n)$, step $t \in \{0, \dots, n-1\}$ visits $y_t = \mathrm{LF}^t(\mathrm{orig\_ptr})$ and writes $L[y_t]$ to `out[n - 1 - t]`. If the cycle of `orig_ptr` has length $c < n$, `walk_back` repeats that cycle, which equals writing $L[\mathrm{LF}^t(\mathrm{orig\_ptr})]$ for all $t = 0, \dots, n-1$.

A **labelled interval map** of $[0, n)$ is a partition of $[0, n)$ into $M$ nonempty contiguous intervals $I_a = [s_a, s_a + \ell_a)$ ($a = 0, \dots, M-1$, $s_0 = 0$, $s_{a+1} = s_a + \ell_a$, $\sum_a \ell_a = n$), each carrying an image start $d_a \in [0, n - \ell_a]$, a depth $k_a \ge 1$, and a word $W_a \in \Sigma^{k_a}$ stored in forward output order:
$$W_a[k_a - 1 - j] = L[\mathrm{LF}^j(x)] \quad \text{for all } x \in I_a,\; 0 \le j < k_a,$$
such that $\mathrm{LF}^{k_a}(x) = d_a + (x - s_a)$ for all $x \in I_a$. Its image interval is $J_a = [d_a, d_a + \ell_a)$. When $k_a \equiv k$ is constant, the map $x \mapsto \mathrm{LF}^k(x)$ is a bijection, so $\{J_a\}_{a=0}^{M-1}$ also partitions $[0, n)$ into $M$ disjoint nonempty intervals; let $\pi$ be the unique permutation of $\{0, \dots, M-1\}$ sorting $J_a$ in strictly increasing order ($d_{\pi(0)} = 0$, $d_{\pi(u+1)} = d_{\pi(u)} + \ell_{\pi(u)}$).

---

## Theorem 1 (Zero-Sort $O(M)$ Exact Dual-Order Run-Space Interval Composition & Squaring)

Let $f$ (depth $k_f$, $M_f$ bands, image permutation $\pi_f$) and $g$ (depth $k_g$, $M_g$ bands, image permutation $\pi_g$) be bijective labelled interval maps of $[0, n)$. Then the composite map $h = g \circ f$ (depth $k_f + k_g$) with both its sorted source partition and its exact sorted image permutation $\pi_h$ is constructed in $O(M_f + M_g)$ time and $O(M_f + M_g)$ space with **zero comparison sorts**.

### Proof
1. **Base case ($k=1$, $f = \mathrm{LF}$):** Let $I_0, \dots, I_{r-1}$ be the $r$ maximal equal-byte runs of $L$ in increasing $L$-order ($c_a = L[s_a]$). Within any run $I_a$, $\mathrm{LF}(s_a + t) = d_a + t$ where $d_a = C[c_a] + \sum_{a' < a,\; c_{a'} = c_a} \ell_{a'}$. Because equal-byte runs appear in strictly increasing $d_a$ order within each bucket $c$, counting runs per byte (`bucket_cnt[c]`), taking prefix sums (`bucket_off[c]`), and setting $\pi_1[\text{bucket\_off}[c_a]\text{++}] = a$ produces the exact sorted image order $\pi_1$ in $O(r + |\Sigma|)$ time.
2. **Two-pointer refinement:** Both $\{J^f_{\pi_f(u)}\}_{u=0}^{M_f-1}$ and $\{I^g_b\}_{b=0}^{M_g-1}$ partition $[0, n)$ in strictly increasing coordinate order. Sweeping pointers $u$ and $b$ across $[0, n)$ yields every nonempty intersection $E_e = [L_e, R_e) = J^f_a \cap I^g_b$ (where $a = \pi_f(u)$) in strictly increasing order of $L_e$. Each step advances at least one pointer, so the total number of pieces is
   $$M_h = M_f + M_g - 1 - c_{\text{coinc}} \le \min(n, M_f + M_g - 1),$$
   where $c_{\text{coinc}}$ is the number of coinciding internal endpoints.
3. **Exactness of each piece:** For $x \in I_e := [s^f_a + (L_e - d^f_a),\, s^f_a + (R_e - d^f_a)) \subseteq I^f_a$, we have $f(x) = L_e + (x - s_e) \in [L_e, R_e) \subseteq I^g_b$, hence
   $$h(x) = g(f(x)) = d^g_b + (L_e - s^g_b) + (x - s_e),$$
   so $J_e = [d^g_b + (L_e - s^g_b),\, d^g_b + (R_e - s^g_b)) \subseteq J^g_b$. The emitted word for steps $0 \dots k_f + k_g - 1$ places $W^g_b$ in positions $0 \dots k_g - 1$ (later LF steps = earlier forward output bytes) and $W^f_a$ in positions $k_g \dots k_f + k_g - 1$ (earlier LF steps = later forward output bytes): $W_e = W^g_b \| W^f_a$.
4. **Simultaneous order preservation (eliminating all sorting):**
   - *Source order:* For any fixed $a$, its pieces $E_e$ are visited in strictly increasing order of $L_e$. Since $L_e \mapsto s^f_a + (L_e - d^f_a)$ is strictly increasing, the pieces belonging to $I^f_a$ are emitted in exact increasing source order. Thus counting pieces per $a$ (`src_deg[a]`), prefix-summing to `src_off[a]`, and placing each piece at `idx = src_off[a]++` places all $M_h$ bands in exact sorted source order.
   - *Image order:* Let $v = \pi_g^{-1}(b)$ be the global image rank of $J^g_b$. For any fixed $b$, its pieces $E_e$ are visited in strictly increasing order of $L_e$. Since $L_e \mapsto d^g_b + (L_e - s^g_b)$ is strictly increasing, the pieces belonging to $J^g_b$ arrive in exact increasing image order. Since $J^g_{\pi_g(0)}, \dots, J^g_{\pi_g(M_g-1)}$ are disjoint and strictly increasing, counting pieces per $v$ (`img_deg[v]`), prefix-summing to `img_off[v]`, and setting $\pi_h[\text{img\_off}[v]\text{++}] = \text{idx}$ produces the exact sorted image order $\pi_h$ in $O(M_h)$ time.
5. Applying $f = g = B_m$ iteratively yields $B_1 \to B_2 \to B_4 \to \dots \to B_{2^t}$ in total time $O(\sum_{j=0}^{t} M_{2^j})$ with zero sorting. $\square$

---

## Theorem 2 (Exact $O(M)$ Move-Pointer Navigation & $d$-Balanced Worst-Case Bound)

Let $\{(I_a, J_a, k_a, W_a)\}_{a=0}^{M-1}$ be any (possibly variable-depth, non-bijective) labelled interval map of $[0, n)$ whose image starts $d_a$ are available in sorted order (via $\pi$ for a bijection, or via two sorted lists for Theorem 4).

1. **Move-pointer construction:** For each band $a$, let `dest_band[a]` be the unique index $b \in \{0, \dots, M-1\}$ such that $s_b \le d_a < s_b + \ell_b$, and `dest_off[a]` $= d_a - s_b$. When image starts are traversed in sorted order against sorted source intervals $\{I_b\}$, a single two-pointer sweep computes `(dest_band[a], dest_off[a])` for all $a$ in $O(M)$ time.
2. **Exact transition:** Represent coordinate $x \in [0, n)$ as `(a, off)` with $x = s_a + \text{off}$, $0 \le \text{off} < \ell_a$. Setting `nb = dest_band[a]`, `no = dest_off[a] + off`, and iterating
   ```
   while no >= len[nb] { no -= len[nb]; nb += 1; }
   ```
   terminates with $s_{\text{nb}} + \text{no} = d_a + \text{off} = \mathrm{LF}^{k_a}(x)$ and $0 \le \text{no} < \ell_{\text{nb}}$.
   *Proof:* $s_{\text{nb}} + \text{no}$ is a loop invariant because $s_{\text{nb}+1} = s_{\text{nb}} + \ell_{\text{nb}}$. Since $d_a + \text{off} < d_a + \ell_a \le n = s_{M-1} + \ell_{M-1}$ and every $\ell_j \ge 1$, `no` strictly decreases until $0 \le \text{no} < \ell_{\text{nb}}$.
3. **$d$-balancing bound (Nishimoto–Tabei style):** For any integer $d \ge 2$, suppose an image interval $J_a$ intersects $c_a > d$ source intervals $I_b, I_{b+1}, \dots, I_{b+c_a-1}$. Splitting $I_a$ at the preimages of the source starts $s_{b+d}, s_{b+2d}, \dots$ creates $\lfloor (c_a - 1) / d \rfloor$ new bands. For a bijective map, $\sum_a (c_a - 1) \le M - 1$ (each internal source boundary lies strictly inside at most one image interval), so splitting adds at most $\lfloor (M - 1) / d \rfloor$ bands (total $\le (1 + 1/d) M$) while bounding the `while` loop to at most $d - 1$ iterations on every step in the worst case. $\square$

---

## Theorem 3 (Exact Predecessor-Guarded Band-Native Multi-Lane Stitching)

Let $B$ be any labelled interval map of $[0, n)$ with maximum depth $K = \max_a k_a$, and let $A = \{a_0, a_1, \dots, a_{S-1}\} \subseteq [0, n)$ be $S \ge 1$ distinct anchor rows with $a_0 = \mathrm{orig\_ptr}$.

1. **Guard construction in $O(S \cdot K \log r)$ time:** Using the $r$-run base map $B_1$ (where $\mathrm{FL}(y)$ is evaluated in $O(\log r)$ by binary search on $B_1$'s sorted image starts $d_{\pi_1(u)}$), trace backward along $\mathrm{FL} = \mathrm{LF}^{-1}$ from each anchor $a_m$ for $j = 1, \dots, K - 1$:
   - Let $u = \mathrm{FL}^j(a_m)$, with exact $j$-byte LF word $w_j(u) = (L[\mathrm{LF}^{j-1}(u)], \dots, L[u])$.
   - Update a guard map `guard[u] = (j, m, w_j(u))` iff `u` has no existing guard with smaller distance $j' \le j$.
   - If $u \in A$, stop tracing further predecessors from $a_m$ (because any earlier row reaches $u \in A$ before $a_m$).
   - Note that every anchor $a_m$ itself that is NOT already guarded at distance $< K$ also receives a stop-at-arrival check on its target or — equivalently — we guard distance $j = 1, \dots, K$ from each anchor $a_m$: then **every** row $u$ whose forward LF orbit hits any anchor in $1 \le j \le K$ steps has `guard[u] = (j_min, m_hit, w_{j_min}(u))` where $j_{\min} \in \{1, \dots, K\}$ is the **exact shortest positive distance** along $\mathrm{LF}$ from $u$ to $A$, and $m_{\text{hit}}$ is that first anchor!
2. **Band splitting:** There are at most $S \cdot K$ guarded rows. Splitting every band of $B$ containing a guarded row $u$ into up to 3 sub-bands (left prefix, singleton stop-band $[u, u+1)$ with `is_stop = true`, `emit_len = j_min`, `stop_anchor = m_hit`, `word = w_{j_min}(u)`, and right suffix) preserves the exact partition of $[0, n)$ while adding at most $2 S K$ bands.
3. **Exactness for arbitrary finite bijections (including $\gcd(n, K) > 1$ and multi-cycle $L$):**
   - For each anchor $a_m$, run a lane starting at $a_m$: at each step, if the current band is a stop-band, emit its exact `emit_len` bytes, record `next_anchor[m] = stop_anchor`, and terminate the arc; otherwise emit its $k_a$ bytes and advance via Theorem 2. (Also cap any lane at $n$ emitted bytes so an unanchored separate cycle terminates in $\le n$ bytes.)
   - **No overshoot:** Let $d \ge 1$ be the distance from the current row $x$ to the nearest downstream anchor $a^* \in A$. If $d > K$, then $k_a \le K < d$, so the ordinary step lands at distance $d - k_a \ge 1$ without crossing $a^*$. Once $1 \le d \le K$, $x$ MUST be a singleton stop-band with `emit_len = d` and `stop_anchor = a*`, emitting the exact $d$ remaining bytes and stopping at $a^*$.
   - **Exact reconstruction:** Follow the chain $m_0 = 0, m_1 = \mathrm{next\_anchor}[m_0], \dots$, copying each arc's bytes in reverse-output order from `out[n]` down to `out[0]` (repeating around the cycle of $a_0$ if the chain returns to $a_0$ before $n$ bytes are written, truncating the final partial arc if needed). The output is byte-for-byte identical to `mibz2::bwt::walk_back` for every finite $L \in \Sigma^n$. $\square$

---

## Theorem 4 (Width-Gated Selective Squaring & $O(M')$ Zero-Sort Move-Pointer Assignment)

Let $B_k$ be a bijective depth-$k$ labelled interval map ($M_k$ bands, image order $\pi_k$) and let $\tau \ge 2$ be a width threshold. Partition $B_k$'s bands into **frozen** bands $F = \{a : \ell_a < \tau\}$ (kept at depth $k$) and **active** bands $A = \{a : \ell_a \ge \tau\}$ (composed with $B_k$ to depth $2k$).

1. **Exactness & band bound:** Replacing each $a \in A$ by the nonempty intersections of $J_a$ with $\{I_b\}$ produces a valid variable-depth labelled interval map $B_{\text{adapt}}$ with $k_e \in \{k, 2k\}$ and
   $$M_{\text{adapt}} = |F| + \sum_{a \in A} |\{b : J_a \cap I_b \ne \emptyset\}| \le M_k + M_k - 1 - \sum_{a \in F} (c_a - 1).$$
2. **Zero-sort $O(M_{\text{adapt}})$ move pointers:** Even though $B_{\text{adapt}}$ is no longer bijective (depth-$k$ and depth-$2k$ image intervals can overlap), its image starts decompose into two already-sorted lists:
   - Frozen bands $a \in F$, whose images $J_a$ are already sorted in order of $\pi_k$.
   - Active pieces $e = (a, b)$ ($a \in A$), whose images lie inside $J_b$ in strictly increasing order and are therefore globally sorted once bucketed by $v = \pi_k^{-1}(b)$ (same $O(M_{\text{adapt}})$ linear pass as Theorem 1).
   Two linear two-pointer sweeps against $B_{\text{adapt}}$'s sorted source intervals assign exact `(dest_band, dest_off)` to every band in $O(M_{\text{adapt}})$ total time with zero comparison sorts. $\square$
