# Investigation: BWT-direct return-boundary links, Weiner-link compaction, and shared/batched irreducible-chain acquisition

Append-only record for `permutation-product-discovery--bwt-direct-return-boundaries` (mechanism
`weiner-link-return-boundary-and-chain-duality`, session `cd0a61ba98d5`). Frozen pre-data
registration at commit `98e30191471d82bb36996035d2512d7dcbe29c82`
([`registration.md`](registration.md), SHA-256
`6dde1216a2856a67874935b433305795d1441f0a4618bb7378419d1b77407fa5`).

## Pins and environment

- Base: `origin/master` `c40f43caff5bd10cc618afdbbf15792382da26eb`.
- Corpus: `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`,
  12 windows `w00..w11`), SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`
  (431 blocks total, 233 Open-admitted via `src/open_core.rs` byte-identical to
  `irreducible-chain-derived-runs/src/open_core.rs`, held-out = last 116 blocks, `104,398,845` B).
- Code: `check_theorems.py` (pure Python 3 stdlib), standalone Rust crate `src/main.rs`
  (`#![forbid(unsafe_code)]`, public `mibz2` API only; `cargo fmt --check`,
  `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` clean).
- Pure mathematics, exact checks, constructive witnesses, and operation counts only: **no timing,
  no consumer benchmark, no catalogue row, no production/root code edits.**
- Environment and SHA-256 manifest in [`data/env.txt`](data/env.txt) and
  [`data/SHA256SUMS`](data/SHA256SUMS).

---

## Q1. Exact BWT-direct construction of CST, LCP, copy gaps, and `H(P)` (Theorems 1–4)

Let `L[0..n)` be any string over an ordered alphabet `Σ` of size `σ` (the extended BWT of the
multiset of cycles of its stable `LF` permutation, `FL = LF^-1`), with `r` maximal equal-letter
runs `R_m = [u_m, u_m + ℓ_m)` in `L` and corresponding `F`-bands `B_m = [a_m, a_m + ℓ_m)` where
`FL(j) = j + (u_m - a_m)` for `j ∈ B_m`.

### Theorem 1 (eBWT Explicit-Weiner Completeness & Copy-Gap Certificate)

Start from the root `ε` with interval `[0, n)` and non-empty first-letter child partition
`{I(c) : C[c+1] > C[c]}`. At any branching vertex `u` with child partition `I_1, …, I_k` (`k ≥ 2`):

1. Assign `LCP(g) = |u|` and `owner(g) = u` to the `k - 1` gaps `g` between consecutive children.
2. Scan only the **light children** (`j ≠ argmax_i |I_i|`) to collect candidate symbols `c`, and
   map the children containing `c` via `LF(·, c)`. Recurse on each `c` occurring in at least two
   children (`|new_children| ≥ 2`).

**Proof.** Every finite branching vertex `P` of length `d ≥ 1` writes as `P = c · Q` where two
rows begin with `P a` and `P b` (`a ≠ b`). Because every rotation of every cycle is a row of the
extended BWT, their forward shifts `FL` begin with `Q a` and `Q b`, so `Q` is branching and `c`
occurs in `L` inside at least two distinct child sub-intervals of `Q` (and hence in at least one
light child of `Q`). By induction on `d`, every finite branching vertex `P` is reached by a unique
path of explicit Weiner links from `ε` and visited exactly once. Conversely, if `c` occurs in
`I(Q a)` and `I(Q b)` (`a ≠ b`), then `c Q a` and `c Q b` both occur, so `c Q` is a finite
branching vertex with exact child partition `{LF(I_j, c) ≠ ∅}` and depth `|Q| + 1`. By Fine–Wilf,
every finite gap has `LCP < n` and belongs to a unique finite branching vertex; copy gaps
(`ω_g = ω_{g+1}`, `LCP = ∞`) never separate two distinct following letters and are left unassigned.
Given the resulting finite `LCP` array and `T_WL(L)`, prefix-tree `LCA(u, v)` is `RMQ` over gaps
between `I(u)` and `I(v)` (treating unassigned copy gaps as `+∞`), and a DFS of `T_WL(L)`
maintaining active strict ancestors ordered by preorder `(lo, -hi)` computes every `H(P)` directly
from `L` without full inversion, `SA`, or text `T`. ∎

### Theorem 2 (`O(r)`-Compaction of the Explicit Weiner-Link Tree `T_WL(L)`)

**Statement.** Every leaf of `T_WL(L)` owns at least one irreducible pair (`L[g] ≠ L[g+1]`).
Consequently:

$$\#\{\text{leaves of } T_{\text{WL}}(L)\} \le r - 1, \qquad \#\{\text{Weiner-branching nodes of } T_{\text{WL}}(L)\} \le r - 2,$$

so the unary-compacted explicit Weiner-link tree `T̃_WL(L)` has at most `2r - 2` nodes independent
of `n`.

**Proof.** Any leaf `P` of `T_WL(L)` is a branching vertex (`k ≥ 2` children) and therefore owns
at least one adjacent gap `g = (i, i+1)` between consecutive children `I_1, I_2`. If
`L[i] = L[i+1] = c`, then `c` occurs in both `I_1` and `I_2`, giving an explicit Weiner link
`P --c--> cP` and contradicting that `P` is a leaf. Hence `L[i] ≠ L[i+1]` (an irreducible pair).
Since distinct branching vertices own pairwise disjoint gap sets and there are exactly `r - 1`
irreducible pairs, `T_WL(L)` has at most `r - 1` leaves and thus at most `r - 2` nodes of
out-degree `≥ 2`. ∎

### Theorem 3 (Weiner-Link Deficit Monotonicity for `H(P)`)

Define the return-boundary deficit `Δ(P) := |P| - |H(P)|`.

**Statement.** For every branching vertex `P` and explicit Weiner link `P --c--> cP`:

$$|H(cP)| \le |H(P)| + 1 \quad\Longleftrightarrow\quad \Delta(cP) \ge \Delta(P),$$

and equality `|H(cP)| = |H(P)| + 1` implies that `H(cP) = c · H(P)` is itself an explicit Weiner
link from `H(P)` (with `c · ε = c`).

**Proof.** Let `X = cP` (`X[0] = c`, `X[1..|P|] = P[0..|P|-1]`) and `m = |H(X)|`. If `m ≤ 1`,
`|H(X)| ≤ 1 ≤ |H(P)| + 1`. If `m ≥ 2`, there exists `t ∈ [1, |P| + 1 - m]` with
`X[t..t+m) = X[0..m)`. Dropping the first symbol of both occurrences yields
`P[t..t+m-1) = P[0..m-1)` with `t ≥ 1` and `t + (m - 1) ≤ |P|`, so `|H(P)| ≥ m - 1`, i.e.
`|H(cP)| ≤ |H(P)| + 1` and `Δ(cP) = |P| + 1 - |H(cP)| ≥ |P| - |H(P)| = Δ(P)`. When equality holds,
`H(cP)` is the prefix of `cP` of length `|H(P)| + 1`, hence `H(cP) = c · H(P)`. By the
return-boundary theorem, `H(cP)` is an explicit branching vertex of the context tree; by Theorem 1,
its suffix link `H(P) --c--> c · H(P)` is an explicit Weiner link. ∎

### Theorem 4 (Forward/Backward First-Hit Duality & Width-1 `F`-Band Extinction)

For any context section `W = I(w) = [lo, hi)`:

1. **Forward (`F_W` letter boundaries, count `σ_D(W) - 1`):** An inner gap `g` of `I(w)` has
   `F_W(g) ≠ F_W(g+1)` iff `|H(P_g)| < |w|` iff no strict ancestor `S` of `P_g` in `T_WL(L)`
   satisfies `I(S) ⊆ I(w)`, i.e. iff `P_g` is a **first-hit of `I(w)` descending `T_WL(L)`**
   (`LF` direction, pruning immediately on `I(P) ⊆ I(w)`).
2. **Backward (`L_W` run boundaries, count `r_D(W) - 1`, `#2525`):** An inner gap `g` of `I(w)`
   has `L_W(g) ≠ L_W(g+1)` iff `g` is a **first-hit of `I(w)` descending `Λ^-1`** (`FL` direction
   from an `L`-run boundary `τ`).
3. **Width-1 `F`-Band Extinction:** On gap coordinates `g ∈ [0, n-1)`, `Λ^-1(g) = g + (u_m - a_m)`
   is defined iff `g ∈ [a_m, a_m + ℓ_m - 1)` for some `F`-band `B_m` of width `ℓ_m ≥ 2`. Every
   `F`-band cut `(a_m - 1, a_m)` is a `Λ^-1`-terminus (head of a `Λ`-chain), and every width-1
   `F`-band (`ℓ_m = 1`) contributes an empty gap interval `[a_m, a_m)` and propagates zero pairs.

### Exhaustive verification (`check_theorems.py`, `data/check_theorems.json`)

Checked exhaustively against an independent cycle-unfolding extended-BWT reference over ALL
strings `L ∈ {a,b}^n` (`n = 1..12`) and `L ∈ {a,b,c}^n` (`n = 1..8`), all occurring contexts
`1 ≤ |w| ≤ 3` (`7.54 s`):

| Quantity | Exhaustive count | Failures |
|---|---:|---:|
| Strings `L` (every extended BWT, incl. non-primitive & multi-cycle) | 18,030 | 0 |
| Finite branching contexts `P` (exact intervals + `H(P)`) | 115,784 | 0 |
| Finite gaps / copy gaps (`LCP = ∞`) matched row-for-row | 128,768 / 17,128 | 0 |
| Explicit Weiner links verified for Theorem 3 (`h_jumps` / `h_eq`) | 97,802 (`55,014` / `42,788`) | 0 |
| Context cases `(L, w)` checked for Theorem 4a & 4b | 242,121 | 0 |
| `F_W` boundaries (pruned `T_WL` first-hit) / `L_W` boundaries (`Φ_k^{≥2}`) | 129,344 / 162,940 | 0 |

---

## Q2. Layer separation, constructive obstructions, and `H`-jump compressibility

### Strict separation of the three acquisition layers

1. **Layer 1 (Combinatorial: CST, LCP, copy gaps, `{P -> H(P)}`, `{F_W}`, `{σ_D(W)}`):**
   Directly constructible from `L` without inversion (Theorem 1), yet **does not determine Layer 2
   (`{ρ_C}` or `{L_W}`)** even on primitive binary single-cycle BWTs:
   - **Smallest extended-BWT witness (`n = 4`):** `L1 = abaa` (`{a, aab}`) vs `L2 = baaa` (`aaab`)
     have identical ordered CST intervals, `LCP = [2, 1, 0]`, `H(P)`, and every `F_W`, yet distinct
     `ρ_a`: `[0, 2, 1]` vs `[2, 0, 1]`.
   - **Smallest primitive single-cycle witness (`n = 6`):** `T1 = aababb` (`L1 = babbaa`) vs
     `T2 = aabbab` (`L2 = bbaaba`) are both primitive single-cycle binary blocks with identical
     ordered CST intervals, `LCP = [1, 2, 0, 2, 1]`, `H(P)`, and every `F_W`, yet distinct
     `ρ_a` (`[2, 0, 1]` vs `[1, 2, 0]`) and distinct derived columns `L_a` (`201` vs `120`).
2. **Layer 2 (Depth-1 routing: `{ρ_C}` + Layer 1 ⇔ entire canonical family `{L_W}`):**
   Determines every canonical derived column `L_W(j) = F_W(ρ_W(j))`, yet **forgets Layer 3
   (exact emission `{η_W}`)** (`aabbcc` vs `aaccbb`, verified exact in `check_theorems.py`, plus
   `(σ - 1)!` doublet collisions and necklace-count forgetting from `#2520`).
3. **Uncompressed size obstruction:** `T = a^{n-1}b` has `r = 2`, `leaves = 1`, `weiner_branch = 0`,
   yet `V_branch = n - 1 = Θ(n)` (verified at `n = 10, 50, 200`), so any uncompressed enumeration
   of all branching vertices requires `Ω(n)` steps even at `r = 2`.

### `H`-jump compressibility on low-`r` families vs adversarial search

| Family | `n` | `r` | `V_branch` | `leaves` | `weiner_branch` | `total_jumps` | `max_chain_jumps` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `a^{199}b` | 200 | 2 | 199 | 1 | 0 | 1 | 1 |
| `fib_5` (Sturmian) | 8 | 2 | 7 | 1 | 0 | 3 | 3 |
| `fib_7` (Sturmian) | 21 | 2 | 20 | 1 | 0 | 5 | 5 |
| `fib_9` (Sturmian) | 55 | 2 | 54 | 1 | 0 | 7 | 7 |
| `fib_11` (Sturmian) | 144 | 2 | 143 | 1 | 0 | 9 | 9 |
| `fib_13` (Sturmian) | 377 | 2 | 376 | 1 | 0 | 11 | 11 |
| `tm_3..tm_7` (Thue–Morse) | 8..128 | 6..14 | 7..127 | 2..10 | 1..9 | 4..40 | 1..6 |
| Max at `r = 2` (`{a,b}^{≤13}`) | 13 | 2 | 12 | 1 | 0 | 4 (`bbbbbaaaaaaaa` = `fib_6`) | 4 |
| Max jumps/`r` (`{a,b}^{≤13}`) | 13 | 4 | 12 | 3 | 2 | 8 (`bbaaabbbbaaaa`) | 4 |
| Max jumps/`r` (`{a,b,c}^{≤8}`) | 8 | 3 | 6 | 2 | 1 | 5 (`bbbcccaa`) | 2 |

On Sturmian words (`r = 2`), `H`-jumps occur only at Ostrowski/Fibonacci period transitions
(`k - 2 = Θ(log n)` jumps over a unary Weiner chain of length `n - 1`), and exhaustive search
over all `{a,b}^{≤13}` confirms `fib_6` attains the maximum at `r = 2`. On real high-alphabet
Wikidata blocks (Q3 below), however, `H`-jumps are NOT sparse (`3.21 r = 24.12M`).

---

## Q3. Held-out Wikidata census: BWT-direct Weiner-link CST + `H(P)` (116 blocks, counts only)

Exactness gate **PASS** on 116/116 held-out blocks (`data/q3_heldout.tsv`, `data/census.log`):
`N = 104,398,845`, `r = 7,508,693`, `k = 2,831,933`, **`Σ σ_D = 422,571`** (exact row-for-row
match on all `422,455` `F_W` boundaries), `copy_gaps = 0`, 0 Theorem 2 / Theorem 3 / Theorem 4a
failures across all `58,565,920` branching nodes.

| Metric (116 held-out blocks) | Total | Ratio | Per-block min / med / max |
|---|---:|---:|---:|
| `V_branch` (all finite branching nodes) | 58,565,920 | `0.5610 n` | 313,104 / 505,647.0 / 584,305 |
| `leaves(T_WL)` (`≤ r - 1`) | 2,033,066 | `0.2708 r` | 12,976 / 14,634.5 / 48,961 |
| `weiner_branch(T_WL)` (`≤ r - 2`) | 538,090 | `0.0717 r` | 3,333 / 3,878.5 / 10,437 |
| Compacted `T̃_WL` nodes (`leaves + weiner_branch`) | 2,571,156 | `0.3424 r` (`4.39% V`) | — |
| `unary_nodes` (`outdeg = 1`) | 55,994,764 | `95.61% V` | 253,706 / 485,105.5 / 564,653 |
| `mono_l_run_unary` (`I(u)` inside 1 `L`-run) | 55,301,653 | `94.43% V` | 245,971 / 480,256.5 / 559,580 |
| `W_light` (full-tree light-child symbol queries) | 111,001,877 | `1.0632 n` (`9.25× v4d`) | 942,350 / 947,362.5 / 1,056,049 |
| `R_light` (full-tree light-child `L`-run pieces) | 125,845,503 | `1.2054 n` | 1,033,744 / 1,051,384.0 / 1,456,268 |
| **`V_pruned`** (pruned at `I(top_3gram)`) | **7,583,042** | **`0.0726 n` (`12.95% V`)** | 37,024 / 60,008.0 / 114,568 |
| **`W_pruned`** (pruned light-child symbol queries) | **20,800,577** | **`0.1992 n` (`1.73× v4d`)** | 132,339 / 156,890.5 / 356,925 |
| `R_pruned` (pruned light-child `L`-run pieces) | 34,813,396 | `0.3335 n` | 220,574 / 252,893.5 / 744,397 |
| `h_jumps_all` (`Δ(cP) > Δ(P)`) | 24,117,756 | `41.18% V`, `3.212 r` | 182,063 / 207,285.0 / 243,192 |
| `h_jumps_unary` (on unary Weiner edges) | 21,846,452 | `39.02%` of unary edges | 131,116 / 188,124.5 / 210,209 |
| `max_lcp` / `max_h_depth` | — | — | 739..17,637 / 37..540 |

**Verdict (Q3 frozen gate: `V_pruned ≤ 0.15 n` AND `W_pruned ≤ 12.0M`):**
- **SCOPED OBSTRUCTION (FAIL `W_pruned`).** Although Theorem 2 compacts `T_WL(L)` to only `2.57M`
  (`0.342 r`) structural nodes (with `94.43%` of all `58.57M` branching vertices being
  monochromatic-`L`-run unary nodes) and Theorem 4a pruning cuts visited nodes by `87.05%`
  (`V_pruned = 7.58M = 0.0726 n ≤ 0.15 n`), the pruned traversal still performs
  `W_pruned = 20.80M` light-child symbol queries (`34.81M` run pieces, `1.73× v4d`), while full
  CST + `H(P)` performs `111.00M` (`1.063 n`, exceeding full inversion). Moreover, `H(P)` incurs
  `24.12M` (`3.21 r`) `H`-jumps on Wikidata, defeating `O(r)` `Δ`-jump compression, and `F_W`
  still lacks both `ρ_W` and `η_W`.

---

## Q4. Shared / batched `Λ^-1` chain acquisition (116 blocks, counts only)

Exactness gate **PASS** on 116/116 held-out blocks (`data/q4_heldout.tsv`, `data/census.log`):
both **M1** and **M2** reproduce all `741,283` `L_D` run boundaries (`Σ r_D = 741,399`) row-for-row
against direct `LF`-walk ground truth (`C_word = 34,522,200`, `max_wave_depth = 628`).

Note on exact `#2525` step-count reconciliation: our `c_bnd = 20,374,832` counts each step-0 hit
(`46,468`) once, each non-hit's chain length (`1` for `nonhit_cut0`), and each `h ≥ 1` hit's `h`
transitions (`694,815` seeds) without re-counting arrival inside `G_I`; adding `hit_surv_1 =
694,815` yields `20,374,832 + 694,815 = 21,069,647`, matching `#2525` to the single integer.

| Mechanism / metric (116 held-out blocks) | Total | Ratio | Per-block min / med / max |
|---|---:|---:|---:|
| `r` / `r_w2` (width-`≥ 2` `F`-bands) | 7,508,693 / **2,204,908** | **`29.36% r`** (`70.64%` width-1) | 14,219 / 17,152.5 / 35,757 |
| **M3 Step-0 extinction:** `nonhit_cut0 / nonhit_total` | **5,842,295 / 6,767,294** | **`86.33%`** die at step 0 | 37,559 / 41,781.0 / 156,030 |
| M3 Immediate step-0 hits (`hit_step0`, `= #2523 d=1`) | 46,468 | `6.27%` of hitting | 127 / 401.0 / 1,011 |
| M3 Non-hit survival (`t = 1, 2, 4, 8`) | 924,999 / 412,836 / 251,252 / 91,684 | `13.67 / 6.10 / 3.71 / 1.35%` | — |
| M3 Hit survival (`t = 1, 2, 4, 8`) | 694,815 / 685,156 / 685,145 / 407,532 | `93.73 / 92.43 / 92.43 / 54.98%` | — |
| Actual `Λ^-1` pair moves (`c_bnd - hit_step0 - nonhit_total`) | **13,561,070** | `0.1299 n` (`1.13× v4d`) | — |
| **M1 Wavefront:** `B_wave` (distinct `(step, F-band)` lookups) | **1,767,332** | **`0.0169 n`, `0.1473× v4d`** | 9,140 / 13,626.5 / 30,418 |
| M1 Mean batch occupancy (`pair_moves / B_wave`, `c_bnd / B_wave`) | **7.673** (11.529 vs `c_bnd`) | — | — |
| **M2 Squaring:** `S_sq` (`live` + `hit`) | **20,564,141** (`16.15M + 4.41M`) | `0.1970 n` | `sq_rounds` 7 / 9.0 / 10 |
| M2 Total charged `S_sq + Q_sq` (`Q_sq = 7,508,577`) | **28,072,718** | **`0.2689 n`, `2.340× v4d`** | — |
| Residual unshared word spelling `C_word` (`#2525`) | 34,522,200 (`23.59M` fused residual) | `0.3307 n` (`0.226 n` fused) | 218,793 / 280,734.0 / 496,533 |

### Sharp mechanism split on Q4 (frozen gate: `≤ 6.0M = 0.50× v4d` boundary-acquisition work)

1. **M2 (Width-`≥ 2` pruned pair-domain squaring `Φ_k^{≥2}`): SCOPED OBSTRUCTION (FAIL, `28.07M = 2.34× v4d`).**
   Even though pruning width-1 `F`-bands removes `70.64%` of `F`-bands at `k = 0`, squaring tracks
   all `94.26M` interior pairs along long hitting chains (every offset, seeded or not), fragmenting
   into `16.15M` live pieces + `4.41M` hit pieces across `7..10` squaring rounds.
2. **M1 (`F`-band wavefront batching) + M3 (Step-0 Extinction): CLEARS FROZEN `B_wave ≤ 6.0M` GATE
   (`B_wave = 1.77M = 0.147× v4d`), WITH EXPLICIT ACCOUNTING OF REMAINING WORK.**
   - **What is genuinely eliminated:** Width-1 `F`-band extinction (`70.64%` of runs have width 1)
     kills **`86.33%` (`5.84M / 6.77M`) of all non-hitting seeds at step 0** with zero `Λ^-1`
     steps (leaving only `1.62M` seeds entering step 1), and grouping the remaining `13.56M` pair
     moves by `(step, F-band)` collapses random `F`-band lookups by **`7.67×`** (`11.53×` vs
     `C_bnd`) to only **`1,767,332` distinct `(step, F-band)` activations (`0.0169 n`)**.
   - **What is NOT eliminated (and why this is NOT yet a paid constructor win over `v4d`):**
     (i) Every surviving seed still updates its own pair coordinate (`13.56M = 0.130 n` additions
     and membership tests, unless multi-step `F`-band jumps are also composed along thick runs),
     and (ii) acquiring the `741,283` run boundary positions alone neither assigns the `σ_D = 422,571`
     derived letter codes nor spells the remaining `23.59M` (`0.226 n`) fused word bytes (`34.52M`
     unshared).

---

## Disposition and smallest distinct next question

- **Settled:**
  1. Exact BWT-direct construction of CST, finite LCP, copy gaps, and all `H(P)` for arbitrary
     extended BWTs without inversion (Theorem 1), `O(r)` compaction of `T_WL(L)` (`2.57M = 0.342 r`
     nodes on Wikidata, Theorem 2), deficit monotonicity `Δ(cP) ≥ Δ(P)` (Theorem 3), and
     forward/backward first-hit duality + width-1 `F`-band extinction (Theorem 4), verified with 0
     failures across 18,030 exhaustive extended BWTs (242,121 context cases) and 116/116 held-out
     Wikidata blocks.
  2. Strict separation of Layer 1 (`{H(P), F_W}`), Layer 2 (`{ρ_C, L_W}` — smallest primitive
     witness `aababb`/`aabbab`, `n = 6`), and Layer 3 (`{η_W}` — `aabbcc`/`aaccbb`).
  3. Scoped obstructions on uncompressed/pruned BWT-direct Weiner-link acquisition
     (`W_light = 111.0M`, `W_pruned = 20.8M > 12.0M`), whole-tree `Δ`-jump compression of `H(P)`
     on Wikidata (`24.1M = 3.21 r` jumps), and width-`≥ 2` pair-domain squaring (`28.07M = 2.34× v4d`).
  4. Positive structural certificate & batching mechanism: `86.33%` step-0 non-hit extinction +
     `B_wave = 1.77M` (`0.0169 n`) distinct `(step, F-band)` activations (`7.67×` coalescing of
     `13.56M` pair moves).
- **Smallest distinct next question (not taken here):** Can the `1.62M` step-0 surviving seeds
  (`694,815` hitting + `924,999` non-hitting) be propagated through **monochromatic-`L`-run
  composed jumps** (the `94.43%` unary `T_WL` / `98.8%` `#2523` unary chains) AND paired with
  shared-suffix code/word assignment, or does the `13.56M` pair-coordinate + `23.59M` residual
  spelling floor prevent any `L_D`-run-seeded constructor from beating `OpenCells` (`13.53M` retained
  visits)?
