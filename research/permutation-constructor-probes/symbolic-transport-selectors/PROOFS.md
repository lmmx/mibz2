# Mathematical Proofs & Adversarial Witnesses: Child-Specific Transport Refinement

This document establishes the exact mathematical foundations for `symbolic-transport-selectors` (`permutation-constructor-golf`). All theorems, corollaries, and synthetic separation witnesses are independently verified in [`verify_refinement.py`](verify_refinement.py) and Rust property tests (`cargo test --release`).

---

## 1. Setup & Notation

Following `#2264` (`transport-geometry/PROOFS.md`), let $\Sigma$ be a finite totally ordered alphabet and $L \in \Sigma^n$ ($n \ge 1$) be an **arbitrary** finite array (no single-cycle or valid-BWT assumption). Let:
- $\text{LF}(y) = C[L[y]] + \operatorname{rank}_{L[y]}(L, y)$ and $p = \text{FL} = \text{LF}^{-1}$;
- $W_k(x) = F[x] F[p(x)] \cdots F[p^{k-1}(x)]$ and $I(w) = \{x \in [0, n) : W_k(x) = w\} = [T_w(0), T_w(n))$;
- $S(w) = \{(s_j, d_j, \ell_j)\}_{j=1}^{m(w)}$ be the ordered list of maximal affine transport segments of $p^k|_{I(w)}$, with interior source breakpoints
  $$\mathcal{B}(u) := \{s_2, s_3, \dots, s_{m(u)}\} \subset (T_u(0), T_u(n)), \qquad |\mathcal{B}(u)| = m(u) - 1;$$
- $R_0, \dots, R_{r-1}$ be the maximal runs of $L$, where $R_i = [u_i, u_i + w_i)$ has constant byte $c_i \in \Sigma$ and maps rigidly under $\text{LF}$ to $[v_i, v_i + w_i)$;
- For any interval $I(u) = [i_{\text{lo}}, i_{\text{hi}})$ and symbol $c \in \Sigma$:
  - $r_c(I(u)) := |\{i : c_i = c \land R_i \cap I(u) \ne \emptyset\}|$ (number of maximal $L$-runs of byte $c$ overlapping $I(u)$);
  - $h_c(u) := |\{b \in \mathcal{B}(u) : \exists i \text{ with } c_i = c \land u_i < b < u_i + w_i\}|$ (number of interior parent transport breakpoints lying **strictly inside** a maximal $c$-run of $L$).

---

## 2. Theorem 1 — Exact Child-Specific Refinement Identity

**Theorem 1 (Child-Specific Refinement Count).** *For any arbitrary finite array $L \in \Sigma^n$ ($n \ge 1$), any occurring word $u \in \Sigma^k$ ($k \ge 0$, $|I(u)| \ge 1$), and every symbol $c \in \Sigma$:*
$$m(c \cdot u) = r_c(I(u)) + h_c(u).$$
*In particular, if $r_c(I(u)) = 0$ then $h_c(u) = 0$ and $m(c \cdot u) = 0$.*

**Proof.** By `#2264` Theorems 2–3 (Zero-Coalesce Run-Space Weiner Induction), the exact maximal affine transport segments $S(c \cdot u)$ are in bijection with the nonempty intersection pieces
$$\mathcal{P}_c(u) := \{ S_j \cap R_i : S_j \in S(u),\; R_i \text{ maximal } c\text{-run},\; S_j \cap R_i \ne \emptyset \},$$
with **zero** coalescing between consecutive pieces.

Fix a single maximal $c$-run $R_i = [u_i, u_i + w_i)$ that overlaps $I(u)$, and let its clipped intersection with $I(u)$ be $J_i := R_i \cap I(u) = [\max(u_i, i_{\text{lo}}), \min(u_i + w_i, i_{\text{hi}}))$, a single nonempty contiguous subinterval of $I(u)$. Because $S(u)$ partitions $I(u)$ into contiguous intervals separated by the interior breakpoints $\mathcal{B}(u)$, the number of segments $S_j \in S(u)$ that intersect $J_i$ is **strictly equal to**
$$1 + |\{b \in \mathcal{B}(u) : \max(u_i, i_{\text{lo}}) < b < \min(u_i + w_i, i_{\text{hi}})\}|.$$
Every $b \in \mathcal{B}(u)$ already satisfies $i_{\text{lo}} < b < i_{\text{hi}}$ by definition of interior breakpoints of $I(u)$, so $\max(u_i, i_{\text{lo}}) < b < \min(u_i + w_i, i_{\text{hi}}) \iff u_i < b < u_i + w_i$.

Since maximal $c$-runs are pairwise disjoint, summing over all $r_c(I(u))$ maximal $c$-runs overlapping $I(u)$ counts each interior breakpoint $b \in \mathcal{B}(u)$ lying strictly inside a $c$-run exactly once, yielding
$$m(c \cdot u) = |\mathcal{P}_c(u)| = \sum_{\substack{i : c_i = c \\ R_i \cap I(u) \ne \emptyset}} \bigl(1 + |\{b \in \mathcal{B}(u) : u_i < b < u_i + w_i\}|\bigr) = r_c(I(u)) + h_c(u). \quad \square$$

---

## 3. Immediate Corollaries

**Corollary 1 (Exact Zero-Interior-Split Certificate).**
*For any $c \in \Sigma$ with $r_c(I(u)) \ge 1$:*
$$h_c(u) = 0 \iff m(c \cdot u) = r_c(I(u)) \iff \text{every clipped } c\text{-run } R_i \cap I(u) \text{ lies intact inside a single parent segment of } S(u).$$
*In that case, $S(c \cdot u)$ undergoes zero transport-induced splitting and inherits its exact maximal segment lengths directly from the $c$-runs.*

**Corollary 2 (Exact Decomposition of Global Conservation).**
*Every interior breakpoint $b \in \mathcal{B}(u)$ lies either on an $L$-run boundary (coincident cuts, counted by $c_{\text{coinc}}(u)$) or strictly inside a unique maximal $L$-run of some symbol $c \in \Sigma$. Hence*
$$\sum_{c \in \Sigma} h_c(u) = (m(u) - 1) - c_{\text{coinc}}(u), \qquad \sum_{c \in \Sigma} r_c(I(u)) = r(I(u)),$$
*so summing Theorem 1 over $c \in \Sigma$ recovers `#2264` Theorem 3:*
$$\sum_{c \in \Sigma} m(c \cdot u) = m(u) + r(I(u)) - 1 - c_{\text{coinc}}(u).$$

**Corollary 3 (Non-Materialising Joint Child Pre-Score in $O(m(u) + r(I(u)))$).**
*A single two-pointer sweep over the $r(I(u))$ overlapping $L$-runs and the $m(u) - 1$ interior breakpoints of $S(u)$ computes the exact tuple $(|I(cu)|, r_c(I(u)), h_c(u), m(cu), \operatorname{src\_lo}(cu))$ for every occurring child $c \in \Sigma$ in $O(m(u) + r(I(u)))$ time and $O(|\Sigma|)$ stack memory (`<= 5 KiB`), without allocating, writing, or copying a single child `CompactSeg`.*

**Corollary 4 (Exact Connection to Labelled Interval Composition).**
*In `labelled-band-composition` (`2026-12-01-labelled-band-composition.md`), composing two full-domain labelled permutations $p, q$ produces $B_{\text{raw}} = B_p + B_q - 1 - c_{\text{shared}}$ pieces. Specialising to single-symbol left extension $T_c$ restricted to $I(u)$, the global refinement count decomposes per symbol as $m(cu) = r_c(I(u)) + h_c(u)$: $r_c(I(u))$ is the local partition complexity of the $c$-runs, while $h_c(u)$ measures exact parent-boundary intrusion into $c$-runs.*

**Corollary 5 (Non-Monotonicity of Transport Compressibility $\kappa_{\text{trans}}$ — Scoped Pruning Caution).**
*Transport compressibility $\kappa_{\text{trans}}(w) = |I(w)| / m(w)$ is **not** monotone along Weiner extensions: there exist valid single-cycle BWTs where $\kappa_{\text{trans}}(u) \le 2$ yet a child $c \cdot u$ satisfies $h_c(u) = 0$ and $\kappa_{\text{trans}}(c \cdot u) \ge K$ for arbitrarily large $K$ (Witness Family E2 below). Consequently, aggressively pruning parent $u$ solely by low $\kappa_{\text{trans}}(u)$ can destroy high-$\kappa_{\text{trans}}$ children; pre-scoring children via Theorem 1 distinguishes low-$\kappa$ parents that hide a clean unbroken $c$-run from genuinely fragmented subtrees.*

---

## 4. Controlled Synthetic Separation Witnesses (Verified in `verify_refinement.py`)

To separate $r_c$ from $h_c$, test Corollary 5, and discriminate between competing symbolic selectors and cost models, we construct four explicit valid single-cycle BWT families:

1. **Family E1a vs E1b (Pure $r_c$ vs Pure $h_c$ Separation at Matched $(|I(cu)|, m(cu))$):**
   - **E1a (Run-fragmented, $h_c = 0$):** Construct a valid single-cycle BWT of a string containing $M$ separated copies of a motif `c u` interleaved with distinct preceding contexts so that inside $I(u)$, $c$ appears in $M$ disjoint $L$-runs of equal length $q$ ($r_c(I(u)) = M$), all lying inside a single parent segment ($m(u) = 1 \implies h_c(u) = 0$), giving $|I(cu)| = qM$ and $m(cu) = M + 0 = M$.
   - **E1b (Boundary-shredded, $r_c = 1$):** Construct a valid single-cycle BWT where inside $I(u)$, $c$ appears in a **single** contiguous $L$-run of length $qM$ ($r_c(I(u)) = 1$), while $u$ has $M$ parent transport segments whose $M - 1$ interior breakpoints all fall strictly inside that single $c$-run ($h_c(u) = M - 1$), giving the **exact same** $|I(cu)| = qM$ and $m(cu) = 1 + (M - 1) = M$!
   - *Discriminating role:* Any selector or cost model that depends only on $(|I(cu)|, m(cu))$ treats E1a and E1b identically; any selector using $r_c$ vs $h_c$ separates them cleanly.
2. **Family E2 (Non-Monotone Subtree $\kappa_{\text{trans}}$ Witness for Corollary 5):**
   - A valid single-cycle BWT where word $u$ has many scattered single-byte $L$-runs from distinct non-$c$ symbols (forcing $\kappa_{\text{trans}}(u) \approx 2$) alongside one long unbroken $c$-run of length $q \ge 32$ inside a single segment of $S(u)$, giving $h_c(u) = 0, r_c(I(u)) = 1, m(cu) = 1, \kappa_{\text{trans}}(cu) = q \gg \kappa_{\text{trans}}(u)$.
3. **Family E3 (Single-Defect Rotation from `labelled-band-composition`):**
   - $L = [1, 0, \dots, 0]$ ($n \ge 4, r = 2$): verifies exact $m(0^k)$ and $h_0(0^{k-1})$ for all $k = 1..n$, linking the tight labelled-power obstruction $B_k = \min(n, k + 1)$ directly to unit-increment interior boundary intrusion $h_0$.
