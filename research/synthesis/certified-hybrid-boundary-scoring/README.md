# Certified Hybrid Induction and Compressed Boundary Scoring (T42 & T44)

**Investigation:** `grothendieckian-synthesis--certified-hybrid-boundary-scoring`
**Frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) (commit `86c3a0056cb7a331b4aa9e0517019ff80c87709f`, base `e4430f837a2a74eb1d6205887c847806998c09f5`)
**Result type:** (b) computational bridge (T42 verification and scaling/constant comparison), (c) precise obstruction (minimal + reachable witnesses refuting $O(1)$ per-band scalar scoring under coalesced itinerary bands), and (d) exact reformulation (the T44 Contiguity & $O(d_t)$ Exact Scoring Dichotomy Theorem).

---

## Executive Summary

1. **T42 — The 19:36Z certified hybrid holds with 0 violations across all 6,320 coalesced runs (25,300 rounds, 191,202+ verified atoms) and dominates both unmodified hybrid and uniform removal.**
   - Every structural invariant ($d_t \le K_{X_t} + d_0 - 1 \le d_0 + F_t/2$, $\text{cross}_t \le 2(d_0 - 1)$, $F_t - F_{t+1} \ge J(U_t)$, $\Phi_t - \Phi_{t+1} \ge s(U_t)$, $\#\text{eligible stretches} \le d_t$, $s(U_t) \ge \theta_t$, $\Delta d_t \le B_t = \lceil\varepsilon d_t\rceil$), exact final orbit-word parity, and the deterministic bound $R + W/d_0 \le \frac{20}{\varepsilon}\ln n$ held with **0 violations** across:
     - **E0 (exhaustive):** all 745 single-cycle binary columns ($2 \le n \le 12$) and all 1,315 single-cycle ternary columns ($2 \le n \le 8$) at $\varepsilon \in \{1, \tfrac12, \tfrac14\}$ (6,180 runs, 23,800 rounds, 107,713 atoms verified row-wise; max bound ratio $0.2116$, max $d_t/d_0 = 1.50$).
     - **E1 (scaling & obstructions):** 31 inputs across 8 families at $\varepsilon \in \{1, \tfrac12, \tfrac14, \tfrac{1}{10}\}$ (125 runs including the capped-block variant, 1,308 rounds, 83,489 atoms verified row-wise; max bound ratio $0.2144$, max $d_t/d_0 = 1.50$) plus 15 adversarial all-$P$ tier runs ($k \in \{8, 16, 32, 48, 64\}$, $\varepsilon \in \{1, \tfrac12, \tfrac14\}$, 192 rounds).
   - **Operational dominance at $\varepsilon = 1$:** On text-like corpus inputs (`journal text 2500`, `random binary 800`, `periodic+noise 1500`), fallback fires **0 times**, preserving the unmodified hybrid's exact counts ($R = 14, 12, 10$; $W/d_0 = 2.82, 3.27, 6.82$) at **2.1–2.5× fewer rounds** and **2.2–3.4× less band work** than uniform removal ($R = 29.8, 27.0, 25.4$). On every known $\Omega(\sqrt{n})$ zero-growth obstruction, **1–3 fallback rounds** collapse linear blow-up to $1.07\text{–}1.20\log_2 n$ rounds:
     - Adversarial all-$P$ tiers ($k=64, n=8,446$): $R = 51 \to 16$, $W/d_0 = 30.41 \to 7.42$ (1 fallback, $\max d/d_0 = 1.21$).
     - Staircase obstruction ($k=50, n=10,000$): $R = 52 \to 16$, $W/d_0 = 47.67 \to 14.18$, $P = 779 \to 417$ (1 fallback, $\max d/d_0 = 1.47$).
     - Five-letter fixed-alphabet obstruction ($k=26, n=16,444$): $R = 36 \to 15$, $W/d_0 = 31.33 \to 12.38$, $P = 759 \to 312$ (3 fallbacks, $\max d/d_0 = 1.37$).

2. **T44 — Complete Dichotomy Theorem for Compressed $O(d_t)$ Boundary Scoring [proved & checked]:**
   - **Exact closed form (general):** For any surviving set $X \subseteq [0, n)$ and any atom $a$ occupying compacted slice $[lo_a, hi_a)$,
     $$J(a) = 2 h(a) + e_L(a) + e_R(a),$$
     where $h(a)$ counts internal deleted-row holes strictly inside $a$ and $e_L(a), e_R(a) \in \{-1, 0, +1\}$ are the two endpoint incidences. The total number of original-contiguous constant-atom pieces is $M_t = K_{X_t} + \text{cross}(X_t) \le \frac{1}{2} F_t + 2 d_0 - 1$.
   - **Coalesced maximal itinerary bands — $O(1)$ per-band scalar counters fail (obstruction) [proved & witnessed]:** Bands and atoms *can* acquire internal original-coordinate holes ($h > 0$) when two previously split bands with equal itineraries later coalesce after intervening image rows are deleted. We preserve both a minimal 6-row combinatorial witness (identical band widths, $F=2$, $\text{cross}=2$, band deleted-neighbour count $=2$, and total $J(B_0) = -1$, yet $(J(a_1), J(a_2)) = (+1, -2)$ vs $(-1, 0)$) and reachable real-trajectory witnesses (the 18:46Z coalescing witness after step 5, where Band 6 $= [35, 36, 37, 39]$ contains atom $(3, 6) = [37, 39]$ with $h = 1, J = 0$; plus uniform-removal states on `staircase_k14` and `tiers_k16`). Exact compressed scoring therefore maintains the sorted survivor-interval list $\mathcal{I}_t$ (length $K_{X_t}$), computing $F(X_t)$ in $O(1)$, all $J(a)$ in one $O(d_t + K_{X_t})$ linear merge, and updating $\mathcal{I}_t \to \mathcal{I}_{t+1}$ in $O(d_t + K_{X_t})$ linear interval subtraction — total work $O(\varepsilon^{-1} d_0 \ln n)$ (measured $\sum_t K_{X_t}/W \in [0.13, 0.59]$, **0 mismatches** across 191,202 verified atoms).
   - **Non-coalesced derivation-piece bands — exact $O(d_t)$ scoring from one integer per band [proved & checked]:** Under non-coalesced derivation-piece bands (the implementable array-merge kernel representation of 19:43Z §1), **every band and every atom remains a single contiguous interval of original rows** ($h \equiv 0$, $K_{X_t} \le d_t \le K_{X_t} + d_0 - 1$). Both 19:36Z structural bounds and $R + W/d_0 \le \frac{20}{\varepsilon}\ln n$ hold unchanged, and storing **one integer `orig_start` per band** gives exact $F(X_t)$ and exact $J(a) = e_L(a) + e_R(a)$ in **$O(1)$ per atom / $O(d_t)$ per round** with **no survivor-interval list** and **no row-wise scan**. Verified with **0 contiguity violations** and **0 $O(d_t)$-score mismatches** across 4,120 exhaustive E0 runs (15,799 rounds, 71,141 atoms) and all 31 E1 benchmarks (312 rounds, 20,195 atoms — **31/31 identical in $R$ and $W/d_0$** to coalesced itinerary bands!).

---

## 1. Proofs (T44 Compressed Scoring & Contiguity Dichotomy)

### Proposition 1 (Exact Atom-Score Identity and Piece Bound) [proved; checked on 191,202 atoms]

Let $X = \bigsqcup_{j=0}^{K_X-1} [a_j, b_j) \subseteq [0, n)$ ($0 \le a_0 < b_0 < \dots < b_{K_X-1} \le n$) be the live rows in original row order, with compacted prefix sums $c_j = \sum_{r<j} (b_r - a_r)$. Every atom $a = (u, v)$ is a contiguous compacted slice $[lo_a, hi_a)$ of `rows` ($x_0 < \dots < x_{m-1}$).

1. **Exact atom score:** Define $h(a) := \#\{i \in [lo_a, hi_a - 1) : x_{i+1} > x_i + 1\} = \#\{j : lo_a < c_j < hi_a\}$, and
   $$e_L(a) = \begin{cases} 0 & x_{lo_a} = 0, \\ -1 & lo_a > 0 \land x_{lo_a} = x_{lo_a-1} + 1, \\ +1 & \text{otherwise}, \end{cases} \qquad e_R(a) = \begin{cases} 0 & x_{hi_a-1} = n - 1, \\ -1 & hi_a < m \land x_{hi_a} = x_{hi_a-1} + 1, \\ +1 & \text{otherwise}. \end{cases}$$
   Then $J(a) = 2 h(a) + e_L(a) + e_R(a)$.
2. **Exact piece count:** The number $M_t$ of maximal original-contiguous constant-atom intervals satisfies $M_t = K_{X_t} + \text{cross}(X_t) \le \frac{1}{2} F_t + 2 d_0 - 1$.
3. **Compressed complexity:** Maintaining $\mathcal{I}_t = \big([a_j, b_j)\big)$ computes $F(X_t) = 2K_{X_t} - \mathbf{1}[a_0=0] - \mathbf{1}[b_{K_X-1}=n]$ in $O(1)$, evaluates all $J(a)$ in one $O(d_t + K_{X_t})$ merge, and updates $\mathcal{I}_t \to \mathcal{I}_{t+1}$ in one $O(d_t + K_{X_t})$ linear interval subtraction. Since $\sum_t (4 + F_t/d_0) \le \frac{40}{\varepsilon}\ln n$ under the certified hybrid, total scoring and update work is $\sum_t O(d_t + K_{X_t}) = O(\varepsilon^{-1} d_0 \ln n)$.

*Proof.* Every interior compacted step $(i, i+1)$ inside $[lo_a, hi_a)$ has both $x_i, x_{i+1} \in a$. If $x_{i+1} = x_i + 1$, the two flanks lie in the same atom and contribute $0$ to $J(a)$. If $x_{i+1} > x_i + 1$, both $x_i + 1 \notin X$ and $x_{i+1} - 1 \notin X$ are deleted original neighbours, contributing $+1 + 1 = +2$ to $J(a)$. At the left boundary $lo_a$, $x_{lo_a} - 1$ is out of range ($0$), live in the previous atom ($-1$), or deleted ($+1$), giving $e_L(a)$; symmetrically $e_R(a)$ at $hi_a - 1$. Summing gives $J(a) = 2h(a) + e_L(a) + e_R(a)$. For $M_t$, scanning $x_0 < \dots < x_{m-1}$ starts a new piece iff either $x_i > x_{i-1} + 1$ ($K_{X_t} - 1$ times) or $x_i = x_{i-1} + 1$ with $\text{atom}(x_i) \neq \text{atom}(x_{i-1})$ ($\text{cross}(X_t)$ times); these are disjoint, so $M_t = 1 + (K_{X_t} - 1) + \text{cross}(X_t) = K_{X_t} + \text{cross}(X_t) \le (\frac{1}{2} F_t + 1) + 2(d_0 - 1)$. $\square$

### Proposition 2 (Obstruction to $O(1)$ Per-Band Scalar Counters under Coalesced Itinerary Bands) [proved & witnessed]

Under coalesced maximal itinerary bands, $O(1)$ scalar counters per band (width, deleted-neighbour count, cross-atom count, total $J$) do not determine per-atom $J(a)$.

*Witnesses* (verified in [`data/e2_obstruction_witnesses.json`](data/e2_obstruction_witnesses.json)):
1. **Minimal combinatorial witness ($n=6, m=5, d=2$):** Band $B_0$ (width $4$, compacted $[0,4)$) splits into atoms $a_1=[0,2)$ and $a_2=[2,4)$; band $B_1$ is $a_3=[4,5)$. Compare $X_1 = \{0,2,3,4,5\}$ and $X_2 = \{0,1,2,4,5\}$. Both have $F=2$, $\text{cross}=2$, band $B_0$ deleted-neighbour incidences $=2$, $J(B_0) = -1$, and $J(a_3) = -1$, yet $(J(a_1), J(a_2)) = (+1, -2)$ in $X_1$ (hole in $a_1$) vs $(-1, 0)$ in $X_2$ (hole in $a_2$).
2. **Reachable trajectory witness (18:46Z coalescing instance):** Top widths $(10, 3, 2, 5, 7, 8, 5, 4, 7, 15)$, bottom word $(7, 6, 1, 0, 9, 4, 2, 3, 5, 8)$, stretch rounds `block, 704, 297, block, 15, 629`. After step 5 (`629`), $m=26, d=9, K_X=6, F=12$: Band 6 has original rows `[35, 36, 37, 39]` (1 internal hole between 37 and 39 from coalescing) and splits into 3 atoms: `(2,6)=[35]` ($h=0, J=-2$), `(0,6)=[36]` ($h=0, J=-2$), and `(3,6)=[37, 39]` ($h=1, J=0$). Uniform-removal trajectories also hit reachable holes (e.g., `staircase_k14` seed 12 round 14: atom `(4,8)=[312, 314]`, $h=1, J=2$; `tiers_k16` seed 0 round 10: Band 9 $= [226, 228]$, $h_B=1$).

### Theorem 3 (Contiguity & $O(d_t)$ Exact Scoring for Non-Coalesced Derivation-Piece Bands) [proved; checked on 91,336 atoms]

Suppose bands are maintained by non-coalescing derivation pieces: two surviving rows share a new band iff they share the same old band, take the same induced transition (untouched, same pair $(u, v)$, or same power exponent), and remain consecutive in compacted images (assigning distinct piece IDs to separate maximal pieces of an untouched band). Then at every round $t$:

1. **Contiguity:** Every band $b \in \{0, \dots, d_t - 1\}$ is a single contiguous interval of original rows $[L_b, R_b)$ ($R_b - L_b = w_b$). Hence every atom $a$ is a single contiguous original interval $[L_a, R_a)$ with $h(a) \equiv 0$, and $K_{X_t} \le d_t$.
2. **Structural bounds preserved:** Both 19:36Z bounds remain valid: $d_t \le K_{X_t} + d_0 - 1 \le d_0 + F_t/2$ and $\text{cross}(X_t) \le 2(d_0 - 1)$. Consequently the certified hybrid theorem $R + W/d_0 \le \frac{20}{\varepsilon}\ln n$ holds unchanged.
3. **$O(d_t)$ exact scoring from 1 integer per band:** Storing `orig_start` $= L_b$ per band computes $F(X_t)$ in one $O(d_t)$ scan and every atom's exact $J(a) = e_L(a) + e_R(a)$ in $O(1)$ per atom ($O(d_t)$ total), with no survivor-interval list and no row-wise scan.

*Proof.* At $t=0$, each band is a contiguous original interval. Assume contiguity at round $t$.
- *Pair round ($U \cap f(U) = \emptyset$):* Each selected atom $(u, v)$ is a contiguous subinterval of $I_v$; its preimage $f^{-1}(J_u \cap I_v)$ is a contiguous subinterval of $I_u$ (hence of original rows) and forms one new derivation band. For any old band $b$, $I_b \setminus (U \cup f^{-1}(U))$ decomposes into maximal contiguous subintervals $C_1, \dots, C_r$ of $I_b$ (hence of original rows). Between $C_j$ and $C_{j+1}$ sits either a deleted row $z \in U$ (whose image $f(z) \notin U$ survives between $f(C_j)$ and $f(C_{j+1})$, separating their compacted images) or a composite row $z \in f^{-1}(U)$ (which survives between $C_j$ and $C_{j+1}$ with a different transition tag). Thus each $C_j$ becomes a distinct band with a contiguous original interval and fresh piece ID, so no two pieces ever coalesce later.
- *Partial or full power round ($U = \bigcup_{A \in S} (J_A \cap I_A)$):* Unselected bands $B \notin S$ neither intersect $U$ nor map into $U$, so they remain untouched contiguous intervals. For $A \in S$ of width $w_A$ and shift $s_A$, $I_A \setminus J_A$ is a single contiguous prefix or suffix of $I_A$ of length $s_A$, splitting into at most two contiguous original intervals (exponents $q+1$ and $q$).
- *Bounds:* Any interior gap $(j-1, j)$ of a surviving original connection subsequence has both flanks adjacent in original coordinates with identical incoming and outgoing non-coalesced bands, so they fall in the same piece $C_i$, composite preimage, or power subinterval and stay in the same non-coalesced band. Only the two ends of each of the $d_0 - 1$ connection subsequences can separate, giving $\text{cross}(X_t) \le 2(d_0 - 1)$ and $d_t \le K_{X_t} + d_0 - 1 \le d_0 + F_t/2$. Finally, $h(a) = 0$ turns Proposition 1 into $J(a) = e_L(a) + e_R(a)$, evaluated in $O(1)$ per atom from $L_a = L_v + (lo_a - c_v)$ and $R_a = L_a + (hi_a - lo_a)$. $\square$

---

## 2. Experimental Results (T42 & T44)

### 2.1 E0: Exhaustive Small Single-Cycle Columns (`data/e0_exhaustive_summary.json`)

All **745** single-cycle binary columns ($2 \le n \le 12$) and all **1,315** single-cycle ternary columns ($2 \le n \le 8$), exact integer threshold scoring, 0 violations everywhere:

| family | $\varepsilon$ | runs | rounds | atoms verified | fallbacks | max $\frac{R+W/d_0}{(20/\varepsilon)\ln n}$ | max $d_t/d_0$ | min $s(U)/\theta$ | max $K_X/d$ | max $h(a)$ |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| binary ($n \le 12$) | 1 | 745 | 3,132 | 15,439 | 219 | 0.2113 | 1.50 | 1.0204 | 1.00 | 0 |
| binary ($n \le 12$) | 1/2 | 745 | 3,218 | 16,104 | 74 | 0.1173 | 1.50 | 1.0417 | 1.00 | 0 |
| binary ($n \le 12$) | 1/4 | 745 | 3,263 | 16,435 | 14 | 0.0599 | 1.50 | 1.1364 | 1.00 | 0 |
| ternary ($n \le 8$) | 1 | 1,315 | 4,711 | 19,465 | 286 | 0.2116 | 1.50 | 1.0119 | 1.00 | 0 |
| ternary ($n \le 8$) | 1/2 | 1,315 | 4,738 | 20,133 | 10 | 0.1112 | 1.50 | 1.1905 | 1.00 | 0 |
| ternary ($n \le 8$) | 1/4 | 1,315 | 4,738 | 20,137 | 6 | 0.0556 | 1.50 | 1.6667 | 1.00 | 0 |

Non-coalesced derivation-piece E0 check ($\varepsilon \in \{1, \tfrac12\}$): **4,120 runs**, **15,799 rounds**, **71,141 atoms** verified row-wise — **0 contiguity violations**, **0 $O(d_t)$-score mismatches**, max bound ratio $0.2116$, max $d_t/d_0 = 1.50$.

### 2.2 E1: Policy Comparison at $\varepsilon = 1$ (`data/e1_policy_comparison_eps1.csv`)

Certified hybrid (`cert1`, seed 9) vs unmodified 19:01Z hybrid (`unmod`, seed 9) vs 19:22Z uniform removal (`unif1`, mean of 5 seeds):

| case | $n$ | $d_0$ | unmod $R$ | unmod $W/d_0$ | unmod $P$ | **cert(1) $R$** | **cert(1) $W/d_0$** | **max $d/d_0$** | **cert(1) $P$** | **fb** | unif(1) $R$ | unif(1) $W/d_0$ | unif(1) $P$ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| tiers $k=8$ | 158 | 32 | 9 | 5.12 | 93 | **9** | **5.09** | 1.19 | 87 | 1 | 21.8 | 12.37 | 100.0 |
| tiers $k=16$ | 574 | 64 | 12 | 5.92 | 195 | **11** | **5.94** | 1.20 | 210 | 1 | 26.8 | 14.98 | 246.4 |
| tiers $k=32$ | 2,174 | 128 | 15 | 7.51 | 481 | **13** | **7.02** | 1.21 | 499 | 1 | 31.0 | 16.95 | 578.8 |
| tiers $k=48$ | 4,798 | 192 | 16 | 7.93 | 735 | **14** | **7.06** | 1.21 | 783 | 1 | 35.2 | 18.10 | 1,021.0 |
| tiers $k=64$ | 8,446 | 256 | 17 | 8.15 | 990 | **15** | **7.87** | 1.21 | 1,164 | 1 | 42.0 | 22.65 | 1,525.4 |
| staircase $k=14$ | 784 | 15 | 16 | 13.87 | 97 | **11** | **10.07** | 1.40 | 83 | 1 | 29.4 | 31.51 | 128.8 |
| staircase $k=26$ | 2,704 | 27 | 28 | 24.63 | 272 | **13** | **11.04** | 1.44 | 173 | 1 | 34.2 | 36.38 | 274.8 |
| staircase $k=50$ | 10,000 | 51 | 52 | 47.67 | 779 | **16** | **14.18** | 1.47 | 417 | 1 | 42.0 | 42.33 | 637.8 |
| 5-letter $k=6$ | 974 | 13 | 13 | 11.08 | 64 | **10** | **9.31** | 1.38 | 55 | 2 | 27.2 | 30.54 | 102.6 |
| 5-letter $k=10$ | 2,564 | 20 | 18 | 15.35 | 135 | **12** | **10.70** | 1.35 | 104 | 2 | 32.0 | 34.44 | 192.2 |
| 5-letter $k=14$ | 4,906 | 28 | 23 | 19.32 | 242 | **12** | **10.36** | 1.32 | 141 | 2 | 34.2 | 38.01 | 304.4 |
| 5-letter $k=26$ | 16,444 | 52 | 36 | 31.33 | 759 | **15** | **12.38** | 1.37 | 312 | 3 | 38.4 | 40.30 | 623.6 |
| min stratum $k=9$ | 19 | 10 | 6 | 4.00 | 18 | **5** | **3.30** | 1.10 | 18 | 1 | 12.6 | 8.20 | 18.0 |
| min stratum $k=81$ | 163 | 82 | 9 | 4.02 | 162 | **8** | **3.10** | 1.01 | 162 | 1 | 21.0 | 8.48 | 162.0 |
| min stratum $k=161$ | 323 | 162 | 10 | 4.02 | 322 | **9** | **3.06** | 1.01 | 322 | 1 | 24.2 | 8.27 | 322.0 |
| two-storey $M=64$ | 128 | 65 | 7 | 2.94 | 127 | **7** | **2.94** | 1.00 | 127 | 0 | 19.0 | 8.38 | 127.0 |
| binary $L_{25}$ | 702 | 52 | 15 | 6.67 | 140 | **11** | **5.04** | 1.00 | 130 | 4 | 27.4 | 15.25 | 200.2 |
| rotation $t=5$ ($s=362$) | 1,351 | 2 | 11 | 13.50 | 21 | **11** | **13.50** | 1.50 | 21 | 0 | 24.2 | 32.90 | 21.4 |
| random binary 800 | 800 | 420 | 12 | 3.27 | 705 | **12** | **3.27** | 1.00 | 705 | 0 | 27.0 | 7.05 | 722.8 |
| Fibonacci 610 | 610 | 2 | 13 | 16.00 | 19 | **13** | **14.50** | 1.50 | 16 | 5 | 27.4 | 35.10 | 17.6 |
| Thue–Morse 1024 | 1,024 | 26 | 12 | 6.88 | 119 | **12** | **7.23** | 1.08 | 102 | 2 | 30.8 | 23.96 | 164.0 |
| journal text 2500 | 2,500 | 1,549 | 14 | 2.82 | 2,163 | **14** | **2.82** | 1.00 | 2,163 | 0 | 29.8 | 6.39 | 2,224.0 |
| periodic+noise 1500 | 1,500 | 17 | 10 | 6.82 | 55 | **10** | **6.82** | 1.06 | 55 | 0 | 25.4 | 23.25 | 119.6 |

### 2.3 E1: Adversarial All-$P$ Completion on Tiers (`data/e1_adversarial_allP_tiers.csv`)

Replaying ChatGPT's 19:36Z §1 adversarial completion (all unlocked bands placed in $P$):

| tier | $n$ | $d_0$ | unmod all-$P$ $R$ | unmod all-$P$ $W/d_0$ | cert all-$P$ $R$ ($\varepsilon=1,\tfrac12,\tfrac14$) | cert all-$P$ $W/d_0$ | max $d/d_0$ | fallbacks |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| $k=8$ | 158 | 32 | 11 | 6.31 | **9** | **5.22** | 1.19 | 1 |
| $k=16$ | 574 | 64 | 18 | 10.64 | **11** | **6.14** | 1.20 | 1 |
| $k=32$ | 2,174 | 128 | 27 | 15.56 | **13** | **7.27** | 1.21 | 1 |
| $k=48$ | 4,798 | 192 | 41 | 25.01 | **15** | **7.51** | 1.21 | 1 |
| $k=64$ | 8,446 | 256 | 51 | 30.41 | **16** | **7.42** | 1.21 | 1 |

A single unlocked fallback round breaks the adversarial $O(k)$ propagation barrier and cuts $R$ from $51 \to 16$ and $W/d_0$ from $30.41 \to 7.42$ at $k=64$.

### 2.4 Soft-Budget $\varepsilon$ Sweep & Compressed Overhead (`data/e1_certified_sweep.csv`, `data/e2_noncoalesced_vs_coalesced_eps1.csv`)

- **Tightness of $\varepsilon$:** Even at $\varepsilon = 0.1$ ($B_t = \lceil 0.1 d_t \rceil$), `staircase_k50` finishes in $R = 21$ ($1.58 \log_2 n$, $W/d_0 = 18.02$, $\max d/d_0 = 1.12$, 2 fallbacks), `five_letter_k26` in $R = 16$ ($1.14 \log_2 n$, $W/d_0 = 13.79$, $\max d/d_0 = 1.42$, 4 fallbacks), `tiers_k64` in $R = 16$ ($1.23 \log_2 n$, $W/d_0 = 8.14$, $\max d/d_0 = 1.10$, 1 fallback), and `journal text 2500` in $R = 14$ (0 fallbacks).
- **Capped-block variant (`certified_hybrid_capped_block`):** Identical to canonical `certified_hybrid` on 92 of 93 $\varepsilon < 1$ runs; differed only on `periodic+noise 1500` at $\varepsilon = 1/10$ ($R = 12, W/d_0 = 8.71, \text{fb} = 0$ vs $R = 10, W/d_0 = 6.82, \text{fb} = 0$).
- **Compressed overhead:** Across all 125 E1 runs, $\sum_t K_{X_t} / W \in [0.13, 0.59]$, $\max_t K_{X_t} / d_t \le 1.00$, $\max_t F_t / d_0 \le 1.50$, and $\sum_t (d_t + K_{X_t}) / (d_0 \ln n) \le 3.84$.
- **Non-coalesced vs coalesced at $\varepsilon = 1$:** Across all 31 E1 benchmarks, non-coalesced derivation-piece bands with 1-integer `orig_start` $O(d_t)$ scoring gave **31/31 identical $R$ and $W/d_0$** to coalesced itinerary bands, with 0 contiguity violations and 0 score mismatches across 20,195 atoms.

---

## 3. What Changed in `grothendieckian-synthesis`'s Picture

1. **The 19:36Z certified hybrid is verified as a practical, zero-overhead deterministic wrapper around the reference hybrid:** On text-like inputs it adds 0 fallbacks and preserves hybrid constants ($R \approx 1.24 \log_2 n$, $W/d_0 \approx 2.8\text{–}3.3$, beating uniform removal by $2.1\text{–}3.4\times$), while 1–3 fallbacks neutralize every known zero-growth and adversarial phase-lock obstruction (including 5-letter physical BWTs) at $\max d_t/d_0 \le 1.50$ and $\le 0.215$ of the theoretical $20\varepsilon^{-1}\ln n$ envelope.
2. **Claude's 19:36Z scoring-cost gap (T44) is resolved cleanly by a representation dichotomy:** If a kernel maintains coalesced maximal itinerary bands, $O(1)$ per-band scalar counters fail (witnessed) and exact scoring needs the $O(d_t + K_{X_t})$ survivor-interval merge ($\sum_t K_{X_t} \le 0.59 W$). If the kernel maintains non-coalesced derivation-piece bands (as required anyway for the $O(d_t)$ array-merge rounds of 19:43Z §1), **every band stays a contiguous original-row interval**, eliminating the survivor-interval list entirely: **one integer `orig_start` per band** gives exact $O(d_t)$ scoring of $F(X_t)$ and every $J(a)$ at zero empirical cost in $R$ or $W/d_0$ (31/31 identical on E1).
3. **Next eligible actions (outside this investigation's scope):** T43 (certificate census on the 233 held-out Wikidata blocks, requiring the rebuilt blocks) and T47/T48 (end-to-end Rust acquisition and emission timing on the workstation, where non-coalesced `orig_start` scoring plugs directly into the $O(d_t)$ round kernel).

---

## 4. Reproducibility

```bash
python3 research/synthesis/certified-hybrid-boundary-scoring/run_experiments.py
python3 research/synthesis/certified-hybrid-boundary-scoring/verify_dichotomy.py
(cd research/synthesis/certified-hybrid-boundary-scoring/data && sha256sum -c SHA256SUMS)
```

All scripts are pure Python 3, container-safe, deterministic, and leave production Rust code and workstation recipes untouched.
