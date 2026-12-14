# Frozen Protocol: Certified Hybrid Induction and Compressed Boundary Scoring (T42 & T44)

**Investigation:** `grothendieckian-synthesis--certified-hybrid-boundary-scoring`
**Base pin:** `e4430f837a2a74eb1d6205887c847806998c09f5` (`origin/master`)
**Form of result sought:** (b) computational bridge (exact verification and constant/scaling measurements of the 19:36Z certified hybrid with soft band budget $B_t = \lceil \varepsilon d_t \rceil$), (c) precise obstruction (minimal witness and proof that $O(1)$ scalar per-band counters cannot determine per-atom $J(a)$ when an atom's original-coordinate footprint fragments), and (d) exact reformulation ($O(d_t + K_{X_t})$ compressed survivor-interval merge computing $J(a)$ and $F(X_t)$ identically to row-wise scoring in $O(\varepsilon^{-1} d_0 \ln n)$ total work).

## 1. Question

1. **(T42 — Certified hybrid & deterministic bound):** Under the 19:36Z certified hybrid policy on itinerary-attached maximal bands—accepting the reference hybrid batch whenever it fits the soft band budget $B_t = \lceil \varepsilon d_t \rceil$ and satisfies $s(U) = |U|/m_t + J(U)/(8 d_0) \ge \frac{\varepsilon}{40}(4 + F_t/d_0)$, and otherwise taking the better unlocked deterministic candidate (conditional-expectation $P/Q$ roles with the top-$B_t$ positive-score stretches, or the top-$B_t$ positive-score self-atoms)—do all structural invariants ($d_t \le d_0 + F_t/2$, $\text{cross}_t \le 2(d_0-1)$, $F_t - F_{t+1} \ge J(U_t)$, $\Phi_t - \Phi_{t+1} \ge s(U_t)$, $\#\text{stretches} \le d_t$, $s(U_t) \ge \theta_t$, $\Delta d_t \le B_t$) and the deterministic bound $R + W/d_0 \le \frac{20}{\varepsilon} \ln n$ hold without exception across exhaustive small single-cycle columns, synthetic obstructions (including adversarial all-$P$ tier completions, staircase obstructions, 5-letter fixed-alphabet obstructions, minimal-stratum chains), and corpus inputs? What are the measured constants for $R$, $W = \sum_t d_t$, $W/d_0$, $\max_t d_t / d_0$, productions $P$, and fallback rate across $\varepsilon \in \{1.0, 0.5, 0.25, 0.1\}$, compared against unmodified hybrid and uniform removal?
2. **(T44 — Compressed scoring & fragmentation):** Can $J(U)$ be computed exactly without row-wise scans? Specifically:
   - Do $O(1)$ per-band scalar counters suffice to determine per-atom $J(a)$, or can original-coordinate holes fragment inside a single band/atom so that two states with identical per-band scalars produce different per-atom $J(a)$?
   - Does the exact compressed identity $J(a) = 2 h(a) + e_L(a) + e_R(a)$, evaluated via a linear merge of the sorted survivor-interval list $\mathcal{I}_t$ (length $K_{X_t}$) and the sorted atom intervals (length $\le 2d_t - 1$) and updated by linear interval subtraction, match row-wise $J(a)$ and $F(X_t)$ with 0 discrepancies across every round and atom of T42, and what is its actual compressed work ratio $\sum_t K_{X_t} / W$ and per-round peak $K_{X_t} / d_t$?

## 2. Material Drawn On (Pinned at `e4430f837a2a74eb1d6205887c847806998c09f5`)

- `docs/journal/2026-12-08-exchange/1936-chatgpt.md`
- `docs/journal/2026-12-08-exchange/1936-claude.md`
- `docs/journal/2026-12-08-routing-and-spelling/hybrid_rounds_check.py`
- `docs/journal/2026-12-08-routing-and-spelling/boundary_potential_check.py`
- `docs/journal/2026-12-08-routing-and-spelling/hybrid_certificate_check.py`
- `docs/journal/2026-12-08-routing-and-spelling/staircase_obstruction_check.py`
- `docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py`
- `docs/journal/2026-12-08-routing-and-spelling/uniform_removal_check.py`
- `docs/journal/2026-12-08-routing-and-spelling/minimal_stratum_chain_check.py`
- `docs/journal/2026-12-08-exchange/1922-chatgpt.md` (§4 five-letter fixed-alphabet obstruction)

Non-duplication boundary: `grothendieckian-synthesis--hybrid-budget-induction-bounds` holds 19:01Z T35–T37 (uncertified hybrid scaling, Conjecture W soft-budget sweep, and 19:01Z witness replays), and PR `#2916` holds T27 (end-stretch hybrid tier scaling and phase-role lock). This investigation tests the 19:36Z certified hybrid policy (T42) and compressed boundary scoring (T44) only.

## 3. Exact Policy & Variant Specification

All runs use maximal itinerary-attached bands (`mode='itin'`), where a band is a maximal interval of surviving rows with consecutive compacted images and identical itinerary tuple of original band labels.

- **Original-coordinate boundary count:** $F(X) = \#\{1 \le j < n : (j-1 \in X) \neq (j \in X)\}$.
- **Per-atom signed incidence score:** For atom $a = (u, v)$ occupying compacted slice $[lo_a, hi_a)$, $J(a) = \sum_{y \in a} \sum_{z \in \{y-1, y+1\} \cap [0,n)} (\mathbf{1}[z \notin X] - \mathbf{1}[z \in X \land \text{atom}(z) \neq a])$, and $s(a) = |a|/m + J(a)/(8 d_0)$.
- **Budget and threshold:** $B_t = \lceil \varepsilon d_t \rceil$, $\theta_t = \frac{\varepsilon}{40}(4 + F_t / d_0)$.
- **Hybrid proposal (`certified_hybrid`):**
  - If self-atoms exist: propose full block round `U = block` (budget cost $\Delta d_{\text{block}} = \sum_{A \text{ self}} \mathbf{1}[v_A > 0]$).
  - Else: compute greedy phase roles via `phase_rounds.phases`, complete unlocked bands with best of `tries=16` random completions (seed 9; also tested with adversarial `all-P` completion on tiers) under the full band-neutral stretch rule (`choose(..., 'stretch')`, budget cost $\le 0$).
  - Accept iff predicted band growth $\le B_t$ AND $s(U) \ge \theta_t$.
- **Unlocked deterministic fallback (when hybrid proposal is rejected):**
  - *Pair candidate:* fix $(P, Q)$ deterministically by sequential conditional expectation over bands $0, \dots, d-1$ maximizing $\mathbb{E}[\sum_{a=(u,v), u \neq v} s(a)\mathbf{1}[u \in P, v \in Q]]$. Partition eligible atoms into maximal abutting stretches inside segments (between corners). Sort positive-score stretches descending by $s(\text{stretch})$ (tie-break by mass, then start index) and take the first $\min(B_t, \#\text{positive stretches})$.
  - *Power candidate:* collect all self-atoms $(A, A)$ with $s(A, A) > 0$, sort descending by $s(A, A)$ (tie-break by mass, then band id) and take the first $\min(B_t, \#\text{positive self-atoms})$.
  - Choose the candidate with larger $s(U)$ (pair on ties if nonempty).
- **Variant (`certified_hybrid_capped_block`):** Identical except that when self-atoms exist and $\Delta d_{\text{block}} > B_t$ (possible when $\varepsilon < 1$), the hybrid proposal first tries the top-$B_t$ self-bands by mass before falling back. Reported separately from canonical `certified_hybrid`.

## 4. Checks, Corpus, and Falsifiers

1. **Exhaustive exactness & counterexample search (E0):** All 745 single-cycle binary columns ($2 \le n \le 12$) and all single-cycle ternary columns ($2 \le n \le 8$) at $\varepsilon \in \{1.0, 0.5, 0.25\}$. Assert every invariant, compressed-vs-rowwise $J(a)$ equality on every atom of every round, exact final itinerary rotation, and $R + W/d_0 \le \frac{20}{\varepsilon}\ln n$. Any violation is preserved as a counterexample witness.
2. **Benchmark & obstruction scaling suite (E1):**
   - Tiers `k = 8, 16, 32, 48, 64` (standard seed=9 AND adversarial all-P completion)
   - Staircase obstruction `k = 14, 26, 50`
   - Five-letter fixed-alphabet obstruction (`1922-chatgpt.md` §4) `k = 6, 10, 14, 26`
   - Minimal-stratum chain `k = 9, 21, 49, 81, 161`
   - Two-storey `M = 16, 32, 64`, binary `L_25`, rotation recurrence `t = 1..5`
   - Corpus: `random binary 800`, `Fibonacci 610`, `Thue-Morse 1024`, `journal text 2500`, `periodic+noise 1500`
   - Sweep $\varepsilon \in \{1.0, 0.5, 0.25, 0.1\}$; compare against unmodified hybrid and uniform removal (mean of 5 seeds).
3. **Compressed scoring & per-band obstruction (E2):**
   - Verify compressed `SurvivorIntervals` linear merge ($O(d_t + K_{X_t})$) against row-wise $J(a)$ and $F(X_t)$ on 100% of rounds and atoms in E0 and E1.
   - Extract and verify a minimal witness demonstrating that $O(1)$ scalar per-band counters do not determine per-atom $J(a)$.
   - Record $\max_t h(a)$, $\max_t (K_{X_t}/d_t)$, $\sum_t K_{X_t} / W$, and $\sum_t (d_t + K_{X_t}) / (d_0 \ln n)$.

## 5. Finite Effort Budget

Container-safe Python 3 implementation and verification only; total compute budget $\le 5$ minutes wall time on the development VM. No production Rust edits, no workstation jobs, no unsafe code.
