# Exact Proofs & Invariants: Move-Structure Band Squaring

All four theorems hold for arbitrary finite last-column arrays $L \in \Sigma^n$ ($n \ge 1$) and arbitrary starting row $0 \le \text{orig\_ptr} < n$ — without requiring $L$ to be a valid single-cycle BWT, primitive, or divisible by $k$.

## Theorem 1 (Exact $O(r)$ Monotone-Pointer Construction of $M_1$ from `Runs`)

**Statement.** Let $L \in \Sigma^n$ have $r$ maximal equal-byte runs $(p_i, \ell_i, c_i)$ for $i = 0, \dots, r-1$, with $p_0 = 0$, $p_{i+1} = p_i + \ell_i$, $p_r = n$, and let $C[c] = |\{x \in [0, n) : L[x] < c\}|$ be the $F$-bucket starts. Initialize $j[c] = \max\{m : p_m \le C[c]\}$ for each occurring byte $c \in \Sigma$, and $f_{\text{cur}}[c] = C[c]$. Scanning $i = 0, \dots, r-1$:
1. $q_i \leftarrow f_{\text{cur}}[c_i]$; $f_{\text{cur}}[c_i] \leftarrow q_i + \ell_i$.
2. Advance $j[c_i] \leftarrow j[c_i] + 1$ while $p_{j[c_i] + 1} \le q_i$.
3. Record $\text{dest\_band}[i] = j[c_i]$ and $\text{dest\_off}[i] = q_i - p_{j[c_i]}$.

Then:
- **(Correctness):** For every $i \in [0, r)$ and $0 \le o < \ell_i$, $\text{LF}(p_i + o) = p_{\text{dest\_band}[i]} + \text{dest\_off}[i] + o$, $0 \le \text{dest\_off}[i] < \ell_{\text{dest\_band}[i]}$, and $L[p_i + o] = c_i$.
- **(Complexity):** The total number of pointer increments in Step 2 across the entire block is strictly at most $r$.

**Proof.** Within any fixed byte $c$, the runs $i_1 < i_2 < \dots < i_t$ having $c_{i_s} = c$ satisfy $q_{i_1} = C[c] < q_{i_2} < \dots < q_{i_t} < C[c+1]$, so $j[c]$ moves monotonically through the set of run indices $\{m : p_m < C[c+1] \land p_{m+1} > C[c]\}$ containing points of $[C[c], C[c+1])$. Because the intervals $[C[c], C[c+1])$ are pairwise disjoint across $c \in \Sigma$, each run boundary $p_m$ ($m \in \{1, \dots, r-1\}$) belongs to at most one interval $(C[c], C[c+1])$, and hence is crossed by at most one cursor $j[c]$. Summing over all $c \in \Sigma$ gives $\sum_c \Delta j[c] \le r - 1 < r$. Exactness of $\text{LF}(p_i + o) = q_i + o$ follows directly from stable tie-breaking of equal bytes in $L$. $\square$

## Theorem 2 (Linear-Array $d$-Balancing Termination & Worst-Case Fast-Forward Bound)

**Statement.** Let $M$ be any move structure with $B_0$ bands partitioning $[0, n)$ into input intervals $[p_i, p_i + \ell_i)$ and bijection-image output intervals $[q_i, q_i + \ell_i)$ ($q_i = p_{\text{dest\_band}[i]} + \text{dest\_off}[i]$). Define the strictly-interior boundary count of band $i$ as
$$\text{span}(i) = |\{m \in \{1, \dots, B - 1\} : q_i < p_m < q_i + \ell_i\}| = \text{end\_band}(i) - \text{dest\_band}(i).$$
Fix any integer $d \ge 2$. Repeatedly splitting any band $i$ with $\text{span}(i) \ge 2d$ at its $d$-th covered input boundary $p_{b + d}$ (emitting piece 1 covering $[q_i, p_{b+d})$ and piece 2 covering $[p_{b+d}, q_i + \ell_i)$) terminates after at most
$$\text{total\_splits} \le \left\lfloor \frac{B_0 - 1}{d - 1} \right\rfloor$$
splits, leaving $B_{\text{final}} \le B_0 + \lfloor (B_0 - 1)/(d - 1) \rfloor$ bands with every band satisfying $\text{span}(i) \le 2d - 1$ (worst-case fast-forward iterations $\le 2d - 1$).

**Proof.** Because the output intervals $[q_i, q_i + \ell_i)$ partition $[0, n)$, every input boundary $p_m$ ($m = 1, \dots, B-1$) lies strictly inside at most one output interval $(q_i, q_i + \ell_i)$, so $\sum_{i=0}^{B-1} \text{span}(i) \le B - 1$. Consider the non-negative potential
$$\Phi = \sum_{j=0}^{B-1} \max\big(0, \text{span}(j) - (d - 1)\big) \le \sum_{j=0}^{B-1} \text{span}(j) \le B_0 - 1.$$
When band $i$ with $s = \text{span}(i) \ge 2d$ is split at input cut $x^* = p_i + (p_{b+d} - q_i)$:
1. Boundary $p_{b+d}$ becomes an exact endpoint of both output pieces, so piece 1 has $\text{span}_1 = d - 1$ (contributing $0$ to $\Phi$) and piece 2 has $\text{span}_2 = s - d \ge d > d - 1$ (contributing $s - 2d + 1$ to $\Phi$). Before the split, band $i$ contributed $s - (d - 1)$ to $\Phi$; thus replacing band $i$ drops $\Phi$ by exactly $(s - d + 1) - (s - 2d + 1) = d$.
2. The single new input boundary $x^*$ falls strictly inside at most one output interval $(q_u, q_u + \ell_u)$, increasing $\text{span}(u)$ — and hence $\Phi$ — by at most $+1$.

Therefore every split strictly decreases $\Phi$ by at least $d - 1 \ge 1$. Since $\Phi_0 \le B_0 - 1$ and $\Phi \ge 0$, at most $\lfloor (B_0 - 1)/(d - 1) \rfloor$ splits can occur before every band satisfies $\text{span}(i) \le 2d - 1$. $\square$

## Theorem 3 (Exact Move-Pointer Band Squaring with Forward-Order LE Packing)

**Statement.** Let $M_k$ be an exact move structure for $\text{LF}^k$ with $B$ bands, where band $i$ maps $[p_i, p_i + \ell_i)$ onto $[q_i, q_i + \ell_i)$ and stores forward-order little-endian $k$-byte word
$$W_k(i) = \sum_{t=0}^{k-1} L[\text{LF}^{k-1-t}(p_i)] \cdot 2^{8t}.$$
For each band $i \in [0, B)$, intersecting $[q_i, q_i + \ell_i)$ sequentially against $M_k$'s bands $j = \text{dest\_band}[i], \text{dest\_band}[i]+1, \dots$ produces $B' \le \min(n, 2B - 1)$ sub-bands in exact source order, where sub-band $(i, j)$ has width $\text{take} \le \min(\text{rem}, \ell_j - \text{off})$, destination $\text{LF}^{2k}(p_{i,\text{sub}}) = q_j + \text{off}$, and packed word
$$W_{2k}(i, j) = (W_k(i) \ll 8k) \mid W_k(j).$$
Then $M_{2k}$ is exact for $\text{LF}^{2k}$, and writing $W_{2k}(b)$ in little-endian order backward from the end of a lane buffer (`cursor -= 2k`) produces bytes directly in forward text order with zero byte-reversal pass.

**Proof.** On sub-band $(i, j)$ starting at $x$, steps $0, \dots, k-1$ of $\text{LF}$ emit $L[x], \dots, L[\text{LF}^{k-1}(x)]$ (stored in bytes $k-1$ down to $0$ of $W_k(i)$) and land at $y = \text{LF}^k(x) = p_j + \text{off}$. Steps $k, \dots, 2k-1$ emit $L[y], \dots, L[\text{LF}^{k-1}(y)]$ (stored in bytes $k-1$ down to $0$ of $W_k(j)$) and land at $\text{LF}^{2k}(x) = q_j + \text{off}$. Shifting $W_k(i)$ left by $8k$ bits places $L[x]$ at byte $2k-1$ and $L[\text{LF}^{2k-1}(x)]$ at byte $0$, which in little-endian memory is $[L[\text{LF}^{2k-1}(x)], \dots, L[\text{LF}(x)], L[x]]$ — exact forward text order. By the interval cut count bound (`labelled-band-composition`), each input boundary of $M_k$ starts one sub-band and each target boundary of $M_k$ splits at most one sub-band, giving $B' \le 2B - 1$. $\square$

## Theorem 4 (Exact $k$-Window Band-Sentinel Multi-Lane Stitching for Arbitrary $n, k, \gcd(n, k)$)

**Statement.** Choose anchor $a_0 = \text{orig\_ptr}$ and pairwise-disjoint $k$-step $\text{LF}$-windows
$$\mathcal{W}(a_m) = \{a_m, \text{LF}(a_m), \dots, \text{LF}^{k-1}(a_m)\} \quad (m = 0, \dots, S-1)$$
such that $|\mathcal{W}(a_m)| = k$ (if $a_0$'s cycle has length $L_{\text{cyc}} < k$, tile that period forward directly from $M_1$). Mark the $\le S \cdot k$ bands of $M_k$ containing any element of $\bigcup_m \mathcal{W}(a_m)$ with a single flag bit `FLAG_SENTINEL`. Each lane $m$ starts at $a_m$ and iterates $M_k$ (at least one step) until landing on a sentinel $\text{LF}^{t_m}(a_{\pi(m)}) \in \mathcal{W}(a_{\pi(m)})$ with $0 \le t_m < k$, having emitted $s_m \cdot k$ bytes into a backward-filling slab. Trimming the leftmost $t_m$ bytes from lane $m$'s slab leaves exact net length $s_m k - t_m \ge 1$ covering $[a_m, \text{LF}^{s_m k - t_m - 1}(a_m)]$. Following $0 \to \pi(0) \to \pi^2(0) \to \dots \to 0$ yields the exact closed cycle of $a_0$ of length $L_{\text{cyc}} = \sum_{m \in \text{cyc}(0)} (s_m k - t_m)$, and tiling that forward-ordered period from `out[0]` to `out[n]` reproduces `mibz2::bwt::walk` byte-for-byte for every $n, k, \gcd(n, k)$, periodic, or multicycle $L$.

**Proof.** On any cycle of length $L \ge k$, any stride-$k$ sequence $x_0, x_k, x_{2k}, \dots$ entering a contiguous $k$-element block $\mathcal{W}(a_m)$ cannot skip over $k$ consecutive cycle elements without landing on a unique element $\text{LF}^{t}(a_m)$ ($0 \le t < k$). Because all windows $\mathcal{W}(a_m)$ are pairwise disjoint and each lane takes $s_m \ge 1$ steps before halting, every lane halts in finite steps at a unique successor $(\pi(m), t_m)$ with $s_m k - t_m \ge k - (k-1) = 1$, partitioning every visited cycle into exact edge-disjoint arcs. On the cycle of $a_0 = \text{orig\_ptr}$, concatenating the trimmed slabs right-to-left places $L[\text{orig\_ptr}]$ at index $L_{\text{cyc}} - 1$ and $L[\text{LF}^{L_{\text{cyc}}-1}(\text{orig\_ptr})] = L[\text{FL}(\text{orig\_ptr})]$ at index $0$. Tiling this $L_{\text{cyc}}$-byte period forward from index $0$ to $n$ matches `mibz2::bwt::walk` (`FL`) and `walk_back` (`repeat_cycle`) identically, whether $L_{\text{cyc}} = n$, $L_{\text{cyc}} \mid n$, or $L_{\text{cyc}} \nmid n$. $\square$

## Exhaustive Verification Summary (`cargo test --release`)

- Exhaustive binary $L \in \{0, 1\}^n$ for $n = 1..9$, 3 `orig_ptr` choices, 10 `MoveConfig` arms ($k \in \{1,2,4,8,16\}$, 1/4/8 lanes, SoA & AoS, $d$-balanced & unbalanced): **`> 30,000` checks, 0 failures** (verifying Theorems 1, 2, 3, and 4 on every case).
- Exhaustive ternary $L \in \{0, 1, 2\}^n$ for $n = 1..6$: **0 failures**.
- `300` seeded stress cases ($n \in [37, 1572]$, alphabet $1..256$, fixed points, run-heavy, strictly periodic, multicycle $L_{\text{cyc}} \nmid n$, multi-lane $K \in \{4, 8\}$) × 10 configs = `3,000` checks: **0 failures**.
- Malformed inputs (`n == 0`, `orig_ptr >= n`, run length mismatch, zero-length run record): **4/4 explicit `Err(...)`**.
