# Registration: acquiring depth-1 first-letter return permutations directly from the BWT

Frozen on 6 December 2026 on `origin/master` `72d51eab1e09833c15f88944542c9595c33b66c2`, before
any implementation, exhaustive check, synthetic search or held-out census. Investigation
`permutation-product-discovery--depth-one-routing-acquisition`, mechanism
`depth-one-return-permutation-acquisition-and-alphabet-halving`.

Diagnostics, proofs, exact finite constructions and exact operation counts only: no timings, no
duplicate consumer benchmark, no production `src/` changes, no `frontier/atlas/catalog.json` edits,
no workstation queue or spending changes.

## Premises and non-overlap

Drawn on (not re-proved):
- **Return-boundary theorem and extended-BWT generalisation**
  ([`return-boundaries-and-the-implicit-context-family.md`](../../../docs/journal/2026-12-05-algebra-of-computational-structures/return-boundaries-and-the-implicit-context-family.md),
  [`extended-derived-bwts-and-the-primary-index.md`](../../../docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md)):
  on any extended BWT column `L` of a multiset of primitive necklaces, the canonical derived BWT
  columns `{L_W}` of all nonempty context sections are mutually determined by (1) the combinatorial
  return-boundary links `P -> H(P)` and copy gaps, and (2) the **first-return permutations
  `{rho_c}_{c in Sigma}`** on the depth-1 first-letter sections `C = I(c)`. The family forgets how
  first-letter sections interleave (Dot's `(sigma - 1)!` doublet family) and exact word emission.
- **Induction-band correspondence**
  ([`2026-12-06-induction-band-correspondence.md`](../../../frontier/atlas/products/2026-12-06-induction-band-correspondence.md)):
  endpoint induction onto a single context section `I(w)` yields `L_D`'s maximal runs with
  `r(L_D) <= r(L)`; marked-row correction `1 + delta - mu` accounts for `741,512 = 741,399 + 111 + 2`.
- **Irreducible-chain derived-run theorem**
  ([`2026-12-06-irreducible-chain-derived-runs.md`](../../../frontier/atlas/products/2026-12-06-irreducible-chain-derived-runs.md)):
  `r_D(I(w)) - 1 = #{L-run boundaries whose Lambda-chain enters int(I(w))}`; row-level chain-seeded
  acquisition is STOP (`0.532 n` / `0.428 n` fused).
- **Constructor STOP**
  ([`2026-12-06-derived-column-rle-constructor.md`](../../../frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md)):
  `v4e` STOP; on the 116 held-out Wikidata blocks `Sigma n = 104,398,845`, `Sigma k = 2,831,933`,
  `Sigma r_D = 741,399`, `v4d` elimination = `11,996,922` steps.

Distinct from live holds:
- `bwt-direct-return-boundaries` (`weiner-link-return-boundary-and-chain-duality`) investigates
  direct Weiner-link CST/LCP/`H(P)` construction and pair-domain/wavefront batching.
- `section-slice-projection` (`context-slice-projection-supply`) investigates backward slice
  projection over the trie of `I(top_3gram)`.
- This investigation studies the **complementary depth-1 routing layer `{rho_c}_{c in Sigma}`**
  and **alphabet-subset Schur-complement acquisition (`A_U`, binary alphabet halving, and
  two-stage factored induction `L -> C -> W`)**, separating informational sufficiency from
  economical acquisition.

## Definitions

Let `L` be any extended BWT column of length `n` over active alphabet `Sigma = Sigma(L)` of size
`sigma = |Sigma|`, with stable `LF(i) = C[L[i]] + rank_{L[i]}(L, i)` and `FL = LF^-1`. Let `r = r(L)`
be the number of maximal equal-letter runs of `L`, and `Bnd(L)` the set of `r - 1` `L`-run
boundaries `(i, i+1)` with `L[i] != L[i+1]`.

- **Depth-1 section:** for `c in Sigma`, `I(c) = [C[c], C[c] + count[c])`. Its backward first-return
  permutation is `rho_c(j) = LF^{t_j}(j)` where `t_j >= 1` is least with `LF^{t_j}(j) in I(c)`
  (equivalently the stable `LF` of the derived column `L_c`, with `r(L_c)` maximal runs and
  `sigma_c` distinct return words).
- **Unlabelled routing bands `b(rho_W)`:** for any section `W` (represented on its contiguous row
  index range `[0, |W|)`), `b(rho_W)` is the number of maximal contiguous slope-`+1` intervals of
  the unlabelled permutation `rho_W`, i.e., `1 + #{0 <= j < |W| - 1 : rho_W(j+1) != rho_W(j) + 1}`.
  This measures the exact compressed size of the **pure routing permutation** (forgetting return
  words and `H(P)`).
- **Chain alphabet:** for each `tau in Bnd(L)`, let `chain(tau)` be its maximal `Lambda`-chain of
  adjacent pairs `(i, i+1)` (`Lambda(i, i+1) = (LF(i), LF(i) + 1)` whenever `L[i] = L[i+1]`), and
  `alph(chain(tau)) = |{c in Sigma : chain(tau) contains an inner pair of I(c)}|`.
- **Alphabet-subset union `A_U`:** for any nonempty `U subseteq Sigma`, `A_U = union_{c in U} I(c)`
  (indexed in ascending row order `0..|A_U|-1`). Its first-return map `LF_{A_U}` is the backward
  first return of `LF` to `A_U`, with labelled return-word column `L_{A_U}` (words starting in `U`
  with no internal `U`-letter) and maximal run count `r(L_{A_U})`.
- **Exact band-elimination operation model `E_elim(S -> T)`:**
  Given a current set of retained rows `S` (initially `[0, n)` with its `r(L)` `L`-run bands, or
  `A_U` with its `r(L_{A_U})` bands, or unlabelled bands `b(rho_{A_U})`) represented as a partition
  into `m_S` maximal slope-`+1` bands `B_p = [lo_p, hi_p) -> [dst_p, dst_p + len_p)`, eliminate
  `S \ T` by standard band composition (endpoint induction) as follows:
  - Maintain each band `B_p` with source interval `[lo_p, hi_p) subseteq S` and destination interval
    `[dst_p, dst_p + len_p) subseteq S`.
  - Any band whose source lies in `T` and whose destination lies in `T` is *settled*.
  - Any band whose source lies in `T` and whose destination lies in `S \ T` (or straddles a target
    band boundary inside `S \ T`) is composed one hop through the band(s) of `S \ T` covering its
    destination: if `[dst_p, dst_p + len_p)` overlaps `k` bands of `S \ T`, it splits into `k`
    pieces, each composed through its covering band in `S \ T`.
  - **Canonical elimination order (frozen, deterministic, zero ambiguity):**
    We record **two** exact, canonical elimination counts for every elimination `S -> T`:
    1. **One-pass backward substitution (`E_sub`, non-recursive / band-by-band):** eliminate
       non-target bands in `S \ T` in increasing source-row order by contracting each non-target
       band `X` into all bands pointing into `X` (the exact dual of `v4d`'s endpoint elimination on
       a general band partition), counting **1 step per piece substitution** (each overlap between
       an incoming band and the eliminated band `X`).
    2. **Frontier hop-composition (`E_hop`, direct `T`-seeded band stepping):** start only from the
       initial bands whose source is in `T`, and repeatedly advance each unsettled piece whose
       destination lies in `S \ T` by one hop through the covering band(s) of `S \ T` until all
       pieces land in `T`, counting **1 step per piece-hop** (each piece advanced across one
       covering band in `S \ T`).
    Notice: `E_hop` never touches bands in `S \ T` unreachable from `T` and charges exact hops on
    pieces; `E_sub` contracts `S \ T` bottom-up (sharing common subpaths through `S \ T`). Both are
    exact discrete operation counts (zero timings), and both are verified to produce the exact
    first-return permutation `rho_T` (and exact labelled run count when labels are kept) on every
    exhaustive and held-out block!

## Frozen questions, conjectures and decision rules

### Q1 — Exact structural theorems and exhaustive extended-BWT verification
Prove and check exhaustively with **0 failures** on:
- All extended BWT columns `L` (every string over `{a,b}` for `n <= 12` and `{a,b,c}` for `n <= 8`:
  primitive, non-primitive `x^q`, multi-cycle, copies included);
- 200 seeded random/run-heavy/periodic texts over `sigma in {4, 6, 8}`, `n <= 200`;
- All 116 held-out Wikidata blocks (first reproducing `Sigma n = 104,398,845`, `Sigma k = 2,831,933`,
  `Sigma r_D = 741,399`, `Sigma r(L) = 7,508,693`; any mismatch halts metrics until reconciled).

Theorems to prove and check:
1. **Sum-of-First-Letter-Runs Identity:**
   `Sigma_{c in Sigma} (r(L_c) - 1) = Sigma_{tau in Bnd(L)} alph(chain(tau))`.
2. **Unlabelled Routing-Band Identity:**
   For every context section `W` (including every depth-1 `I(c)`),
   `b(rho_W) = r(L_W) - #{alpha in [0, sigma_W - 1) : last_{L_W}(alpha) + 1 = first_{L_W}(alpha + 1)}`,
   where `first`/`last` are the min/max row indices of canonical derived letter `alpha` in `L_W`.
   Hence `r(L_W) - (sigma_W - 1) <= b(rho_W) <= r(L_W) <= r(L)`.
3. **Alphabet-Subset Union Bound & Schur-Complement Closure:**
   For every nonempty `U subseteq Sigma`, `LF_{A_U}` is the exact derived extended BWT on `U`-parsed
   return words, `r(L_{A_U}) <= r(L) + |U| - 1`, and for every nested `V subseteq U subseteq Sigma`,
   the first-return map of `LF_{A_U}` onto `A_V` equals `LF_{A_V}` identically (both permutation and
   labelled runs).

### Q2 — Constructive `sigma`-blowup family and global-dependence locality obstruction (finite)
1. **Constructive `sigma`-factor blowup:** construct and verify an infinite family of primitive
   cyclic texts over alphabet size `sigma >= 3` (verified for `sigma = 3..20`) where `r(L) << n`
   yet BOTH `Sigma_c r(L_c) / r(L) = Omega(sigma)` AND unlabelled `Sigma_c b(rho_c) / r(L) = Omega(sigma)`.
   This proves that forgetting interleaving across depth-1 sections can inflate compressed routing
   size by a factor of `Theta(sigma)` even after merging all unlabelled bands.
2. **Global-dependence locality obstruction for `rho_c`:** construct and verify an infinite family
   of primitive BWT pairs `(L_1, L_2)` of length `n` (verified for `m = 1..200`) with identical
   letter counts and identical `L` on `I(c)` and a radius-`Omega(n)` window around `I(c)`
   (differing only by one adjacent transposition at distance `Omega(n)` from `I(c)`), whose depth-1
   return permutations `rho_c` differ (and verify the three-tier separation: `H(P)` vs `rho_c` vs
   exact emission). Report as finite counterexamples in the stated model, not universal lower bounds.

### Q3 — Held-out Wikidata census of the depth-1 routing layer `{rho_c}_{c in Sigma}`
On all 116 held-out Open-admitted Wikidata blocks, measure exact totals, medians and ranges of:
- `n`, `r(L)`, active alphabet size `sigma`;
- `Sigma_c r(L_c)` (sum of depth-1 derived runs), `Sigma_c b(rho_c)` (sum of unlabelled depth-1
  routing bands), `Sigma_c sigma_c` (sum of depth-1 vocabularies), and ratios to `r(L)` and `n`;
- For the target first-letter section `C = I(w[0])` containing `W = I(top_3gram)`: `|C|`,
  `r(L_C)`, `b(rho_C)`, `sigma_C`, and `b(rho_C) / r(L_C)`.

### Q4 — Pricing all-`sigma` acquisition of `{rho_c}_{c in Sigma}` via Schur-complement binary alphabet halving
On all 116 held-out blocks, verify exact recovery of every `rho_c` (`c in Sigma`) and count exact
band-elimination steps (`E_sub` and `E_hop`) for:
- **W (Full inversion / single cycle walk):** `n = 104,398,845` steps (yields all `{rho_c}` + emission).
- **S (`sigma` separate direct eliminations `L -> I(c)`):** summed over all `c in Sigma`.
- **H1 (Binary alphabet halving, balanced by `L`-run count per letter):** recursive Schur complement
  `U = U_0 u U_1`, labelled bands retained at each node.
- **H2 (Binary alphabet halving, balanced by row count `|I(c)|` per letter):** labelled bands.
- **H3 (Unlabelled-merged binary alphabet halving):** same split as the better of H1/H2, merging
  adjacent unlabelled slope-`+1` bands (`b(rho_{A_U})`) after every split (pure Tier-2 routing).

**Frozen decision rule D1 (all-`sigma` depth-1 routing acquisition):**
Binary alphabet halving is *promising as a sub-`n` depth-1 routing constructor* iff the best of
H1/H2/H3 satisfies `min(E_sub, E_hop) <= 0.50 * n` summed over the 116 held-out blocks (with 0
exactness mismatches across all blocks and all `sigma` letters). Otherwise it is a **scoped
obstruction** for band-elimination acquisition of `{rho_c}_{c in Sigma}` directly from `L`, with
the measured blowup `Sigma_c b(rho_c) / r(L)` and level-by-level step mass as the quantitative
explanation.

### Q5 — Pricing single-letter factored acquisition `L -> C -> W` and multi-context amortisation inside `C = I(w[0])`
On all 116 held-out blocks, for `W = I(top_3gram) subseteq C = I(w[0])`:
- Compare exact band-elimination steps (`E_sub` and `E_hop`) of:
  1. **Direct `L -> W`** (baseline);
  2. **Factored two-stage `L -> C -> W`** (both labelled at `C` and unlabelled-merged `b(rho_C)` at `C`);
  3. **Return-boundary row-walk restriction** (`E_elim(L -> C) + |C|`).
- **Multi-context amortisation inside `C = I(w[0])`:** take the top `K in {1, 2, 4, 8, 16}`
  distinct frequent trigrams `W_1, ..., W_K subseteq C` (ranked by interval width, tie-break
  smallest `lo`, skipping any block with fewer than `K` distinct trigrams inside `C` in the
  `K`-specific subtotal and reporting block count). Compute total steps for `K` direct inductions
  `Sigma_j E_elim(L -> W_j)` vs shared factored induction
  `E_elim(L -> C) + Sigma_j E_elim(C -> W_j)`, and determine the exact break-even `K*`.

**Frozen decision rule D2 (single-context factored acquisition):**
Two-stage factoring `L -> C -> W` beats direct induction `L -> W` for a single target trigram iff
`(E_elim(L -> C) + E_elim(C -> W)) <= 0.90 * E_elim(L -> W)` (in the matched step metric) across
the 116 held-out blocks. Otherwise single-context factoring through depth-1 is a **scoped
negative**, and the amortisation crossover `K*` quantifies when acquiring `rho_C` first actually
pays back across multiple contexts sharing first letter `w[0]`.

## Finite budget and deliverables

- **Budget:** 3 active hours, this container only; no timings, no workstation runs, no spend, no
  launches.
- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452`) via `bench/wikidata.py`,
  SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; held-out = last 116
  of 233 Open-admitted blocks (byte-identical admission to `derived-column-rle-constructor` and
  `irreducible-chain-derived-runs`).
- **Deliverables:**
  - Standalone `#![forbid(unsafe_code)]` Rust probe crate (public `mibz2` API only) + Python
    exhaustive/adversarial checker under `research/permutation-product-probes/depth-one-routing-acquisition/`;
  - Append-only `INVESTIGATION.md`, `findings.tsv`, raw per-block TSVs and logs with `data/SHA256SUMS`;
  - Immutable Atlas product receipt `frontier/atlas/products/2026-12-06-depth-one-routing-acquisition.md`;
  - Concise delta in `frontier/deltas/2026-12-06-depth-one-routing-acquisition.md` (and `dead-ends.tsv`
    row if D1/D2 establish a scoped STOP).
