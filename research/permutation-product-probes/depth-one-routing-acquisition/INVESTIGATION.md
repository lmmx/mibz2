# Investigation record: `depth-one-routing-acquisition`

- **Investigation:** `permutation-product-discovery--depth-one-routing-acquisition`
- **Mechanism:** `depth-one-return-permutation-acquisition-and-alphabet-halving`
- **Frozen registration:** [`registration.md`](registration.md), commit
  `d542167b9b568a81d2ab8a5e28a229177c8d2e08` (SHA-256
  `a3a8090aeee7f7d00872068a11f5f49ff7594c0bf358abaad2b5ab8e225ea550`), pushed on base
  `origin/master` `72d51eab1e09833c15f88944542c9595c33b66c2` before any code, search or data.
- **Kind:** mathematical theorems + exhaustive extended-BWT verification + constructive finite
  obstructions + held-out Wikidata operation-count census. Diagnostics and mathematics only: zero
  timings, no consumer benchmark, no production `src/` changes, no catalogue row.
- **Dispositions (frozen rules D1, D2):**
  - **Q1 (Theorems 1–3):** **PROVED & VERIFIED (0 failures)** across `18,225` exhaustive/seeded
    extended-BWT columns (`45,442` depth-1 sections, `88,282` alphabet subsets, `94,302` Schur
    pairs) and `116/116` held-out Wikidata blocks (`10,259` depth-1 sections).
  - **Q2 (Constructive obstructions):** **VERIFIED (0 failures)**: asymptotically tight
    `sigma`-factor blowup (`16.90× r(L)` at `sigma = 20`, `84.5%` of `sigma`, surviving unlabelled
    band merging) and global-dependence locality obstruction at distance `n - 6` from `I(a)`
    (`200` primitive pairs + `200` single-adjacent-transposition extended-BWT pairs).
  - **Q4 / D1 (All-`sigma` acquisition of `{rho_c}_{c in Sigma}` via Schur-complement binary
    alphabet halving):** **SCOPED OBSTRUCTION (STOP).** Best variant `H3_unlab_row_sub` costs
    `129,403,259` steps = **`1.2395 n`** (`17.23× r(L)`), failing `<= 0.50 n` by `2.48×` and
    exceeding a single `n`-step full walk (`1.00 n`) despite beating naive `sigma`-separate
    eliminations (`12.96 n` sub / `59.00 n` hop) by `10.5×–39.0×`. Root cause: Theorem 1's
    chain-alphabet blowup inflates the output layer to `sum_c b(rho_c) = 25,480,892 = 3.394× r(L)`
    (`0.244 n`) and doubles active bands to `14.85M` (`1.98× r(L)`) by halving depth 4.
  - **Q5 / D2 (Single-context factored acquisition `L -> C -> W` and multi-context amortisation
    inside `C = I(w[0])`):** **METRIC SPLIT AT `K = 1`; STRONG WIN AT `K >= 2`.**
    - At `K = 1` (`W = I(top_3gram)`): **PASSES** `<= 0.90×` in frontier hop-composition `E_hop`
      (`0.8225×` direct unlabelled, `116/116` blocks `< 1.00×`), **MISSES** `<= 0.90×` in backward
      substitution `E_sub` (`0.9467×` direct unlabelled, `116/116` blocks in `[0.924, 0.964]`).
    - Literal Return-Boundary row-walk restriction (`L -> C + |C|`) loses decisively (`1.38×` hop,
      `1.96×` sub) because `|C| = 15.67M` is `7.2×` larger than band-level `C -> W` (`2.18M`).
    - Multi-context amortisation inside `C = I(w[0])` crosses over immediately: **`K* = 1` in
      `E_hop`**, **`K* = 2` in `E_sub`** (`0.5542×` at `K = 2`, `0.3688×` at `K = 4`, `0.2899×` at
      `K = 8`, `0.2590×` at `K = 16`, `116/116` blocks).

---

## 1. Exact Proofs (Q1)

Let `L` be any extended BWT column of length `n` over active alphabet `Sigma = Sigma(L)` of size
`sigma`, with stable `LF`, `FL = LF^-1`, sorted first column `F`, maximal `L`-run count `r(L)`,
and `L`-run boundaries `Bnd(L) = {i in [0, n-1) : L[i] != L[i+1]}` (`|Bnd(L)| = r(L) - 1`).

### Theorem 1 (Sum-of-First-Letter-Runs Identity)
> For every extended BWT column `L`,
> `sum_{c in Sigma} (r(L_c) - 1) = sum_{tau in Bnd(L)} alph(chain(tau))`,
> where `alph(chain(tau)) = |{c in Sigma : chain(tau) enters int(I(c))}|`.

*Proof.* By the irreducible-chain derived-run theorem (`#2525`, verified on arbitrary extended
BWTs), for every nonempty context interval `I(w)`, `r(L_w) - 1` equals the number of `L`-run
boundaries `tau in Bnd(L)` whose `Lambda^-1` (`FL`-direction) chain enters `int(I(w))`. Applying
this to every depth-1 context `w = c` (`c in Sigma`) and summing over `c in Sigma`:
`sum_{c in Sigma} (r(L_c) - 1) = sum_{c in Sigma} sum_{tau in Bnd(L)} [chain(tau) meets int(I(c))]
= sum_{tau in Bnd(L)} |{c in Sigma : chain(tau) meets int(I(c))}| = sum_{tau in Bnd(L)} alph(chain(tau))`.
Every term is bounded by `sigma`, so `sum_{c in Sigma} (r(L_c) - 1) <= sigma * (r(L) - 1)`. ∎

### Theorem 2 (Unlabelled Routing-Band Identity — Separating `rho_W` from `L_W`)
> Let `W = I(w)` be any nonempty context section of an extended BWT `L`, with derived column `L_W`
> encoded by canonical 0-based codes `0..sigma_W - 1` ordered by **complete** forward return words
> `r · w`, and backward first-return permutation `rho_W = LF_W` on `[0, |W|)`. Let `b(rho_W)` be
> the number of maximal slope-`+1` intervals of `rho_W`. Then:
> `b(rho_W) = r(L_W) - #{alpha in [0, sigma_W - 1) : last_{L_W}(alpha) + 1 = first_{L_W}(alpha + 1)}`,
> where `first_{L_W}(alpha)` and `last_{L_W}(alpha)` are the minimum and maximum row indices in
> `[0, |W|)` where `L_W` equals `alpha`. Hence `r(L_W) - (sigma_W - 1) <= b(rho_W) <= r(L_W) <= r(L)`.

*Proof.* By the extended derived-BWT theorem (`#2520`), `rho_W` is the stable `LF` of `L_W` under
the complete-return-word order `0 < 1 < ... < sigma_W - 1`. Let `C_W[alpha]` be the start of
derived letter `alpha` in `F_W` (so letter `alpha` occupies `[C_W[alpha], C_W[alpha + 1])`).
Consider any adjacent pair `(j, j + 1)` in `[0, |W|)`:
1. If `L_W[j] = L_W[j + 1] = alpha`, stability gives `rho_W(j + 1) = rho_W(j) + 1`, so `(j, j + 1)`
   is never a break of `rho_W`.
2. If `L_W[j] = alpha != beta = L_W[j + 1]`, then `rho_W(j) in [C_W[alpha], C_W[alpha + 1])` and
   `rho_W(j + 1) in [C_W[beta], C_W[beta + 1])`. Since these buckets are disjoint and ordered by
   code, `rho_W(j + 1) = rho_W(j) + 1` holds if and only if `rho_W(j) = C_W[alpha + 1] - 1`
   (meaning `j` is the **last** occurrence of `alpha` in `L_W`, `j = last_{L_W}(alpha)`),
   `beta = alpha + 1`, and `rho_W(j + 1) = C_W[alpha + 1]` (meaning `j + 1` is the **first**
   occurrence of `alpha + 1` in `L_W`, `j + 1 = first_{L_W}(alpha + 1)`).
Each such `(alpha, alpha + 1)` occurs at most once (for the unique `j = last_{L_W}(alpha)`), and
reduces the number of breaks from `r(L_W) - 1` to `b(rho_W) - 1` by exactly 1. ∎

*Important ordering remark (confirmed by exhaustive check).* Ordering derived codes by **bare**
return words `r` instead of complete return words `r · w` violates Theorem 2 whenever `w` exceeds
a letter inside `r` (e.g., for `c = 7`, bare `(7) < (7, 0, ...)` whereas complete `(7, 7) > (7, 0, ..., 7)`).
With complete return words `r · w`, exhaustive checking gives 0 failures across `45,442` depth-1
sections and `10,259` Wikidata sections.

### Theorem 3 (Alphabet-Subset Union Bound, Non-Prefix-Free Obstruction, and Schur-Complement Closure)
> For any nonempty subset `U subseteq Sigma(L)`, let `A_U = union_{c in U} I(c)` (in ascending row
> order). Let `LF_{A_U}` be the backward first-return map of `LF` onto `A_U`, and `L_{A_U}` the
> sequence of preceding bare `U`-return words along `A_U`. Then:
> 1. **Run bound:** `r(L_{A_U}) <= r(L) + |U| - 1`.
> 2. **Non-prefix-free nuance for `|U| >= 2`:** When `|U| >= 2`, bare `U`-return words are not in
>    general prefix-free in rotation order (e.g., `U = {a, c}` over `{a, b, c}` gives
>    `aa... < ab... < ac...`, splitting return word `a` across two non-contiguous `F`-intervals).
>    Thus `LF_{A_U}` is not in general a standard BWT of bare `U`-return words.
> 3. **Exact Schur-complement transitivity:** For every nested `V subseteq U subseteq Sigma(L)`,
>    the backward first-return map of `LF_{A_U}` onto `A_V` equals `LF_{A_V}` identically (both
>    as permutations and on slope-`+1` band elimination).

*Proof.*
(1) Adjacent pairs `(j, j + 1)` of `A_U` (in re-indexed order) fall into two classes: at most
`|U| - 1` cross-letter pairs bridging from the end of one `I(c_1)` to the start of the next
`I(c_2)`, and interior pairs `(i, i + 1)` lying inside some `I(c)` (`c in U`). Any interior pair
`(i, i + 1)` with differing preceding `U`-return words has a forward `Lambda`-orbit that hits an
`L`-run boundary `tau in Bnd(L)` before re-entering `union_{c in U} int(I(c))` (no straddle can
occur on a union of full first-letter sections, because entering `I(c)` from outside requires
`L[i] = L[i+1] = c`, which maps both rows into `I(c)` together). Hence each interior run boundary
charges injectively to the **first** `Lambda^-1`-hit of its `L`-run boundary `tau` inside
`union_{c in U} int(I(c))`, at most one per `tau in Bnd(L)`. Total run boundaries are therefore at
most `(r(L) - 1) + (|U| - 1)`, so `r(L_{A_U}) <= r(L) + |U| - 1`.
(3) Because `A_V subseteq A_U`, every visit to `A_V` along an `LF`-orbit is a visit to `A_U`;
contracting the complement `[0, n) \ A_U` first and then `A_U \ A_V` visits the exact same
sequence of `A_V` rows in the exact same order. ∎

---

## 2. Exhaustive & Constructive Verification Results (Q1 & Q2)

Checker: [`check_theorems.py`](check_theorems.py) (Python 3.12 stdlib, output
[`data/q1_q2_theorems.json`](data/q1_q2_theorems.json)).

### Q1 Exhaustive Extended-BWT Suite (0 failures)
- **Columns checked:** `18,225` (all `2^n` strings over `{0,1}` for `n = 2..12`, all `3^n` strings
  over `{0,1,2}` for `n = 2..8`, plus `200` seeded cyclic BWTs over `sigma in {4, 6, 8}`, `n <= 200`).
  Because every string `L` is an extended BWT of a multiset of necklaces, this covers all
  primitive, non-primitive `x^q`, copy-gap and multi-cycle columns.
- **Theorem 1:** `0` failures across `18,225` columns (`45,442` depth-1 sections).
- **Theorem 2:** `0` failures across `45,442` depth-1 sections (`15,623` exact label merges).
- **Theorem 3:** `0` bound failures across `88,282` subsets (max observed `r(L_{A_U}) - r(L) = +1`);
  `774` explicit non-prefix-free subsets discovered for `|U| >= 2`; `0` Schur-complement failures
  across `94,302` nested pairs; `0` band-elimination failures.

### Q2.1 Constructive `sigma`-Factor Blowup Family (Tight to Constant `1.00`)
Family: let `B = (b_0, ..., b_{k-1})` be a binary De Bruijn cycle of order `d = 7` (`k = 128`) and
`W = (0, 1, ..., sigma - 1)`. Define primitive cyclic text `T(sigma) = concat_{t=0..k-1} (W · b_t)`
of length `n = k(sigma + 1)`. Every interior staircase letter `j >= 2` forms a single `L`-run of
length `k`, while the `~k/2` `L`-run boundaries generated by `B` have `Lambda^-1`-chains
traversing all `sigma` letters of `W`:

| `sigma` | `n` | `r(L)` (`r/n`) | `sum_c r(L_c)` | `sum_c b(rho_c)` | `sum r(L_c) / r(L)` | `sum b(rho_c) / r(L)` | `% of sigma` |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 3 | 512 | 118 (`23.0%`) | 344 | 343 | `2.915×` | `2.907×` | `96.9%` |
| 7 | 1,024 | 122 (`11.9%`) | 800 | 799 | `6.557×` | `6.549×` | `93.6%` |
| 12 | 1,664 | 127 (`7.6%`) | 1,370 | 1,369 | `10.787×` | `10.780×` | `89.8%` |
| 20 | 2,688 | 135 (`5.0%`) | 2,282 | 2,281 | **`16.904×`** | **`16.896×`** | **`84.5%`** |

As `k / sigma -> infinity`, both `sum_c r(L_c) / r(L) -> sigma` and `sum_c b(rho_c) / r(L) -> sigma`.
At `sigma = 20`, `r(L)` is only `5.0%` of `n`, yet the unlabelled depth-1 routing layer
`sum_c b(rho_c) = 2,281` is `84.9%` of `n`.

### Q2.2 Global-Dependence Locality Obstruction for `rho_c` (Finite Verified)
Over `{a=0, b=1, c=2, d=3}`, define `E_1 = a b d^m`, `E_2 = a c d^m`, `E_3 = a b b d^{m+1}`
for `m = 2..201` (`n = 3m + 9`, `200` pairs verified):
- **Primitive pair (`T_1 = E_1 E_2 E_3` vs `T_2 = E_1 E_3 E_2`):** both are primitive single-cycle
  texts with identical letter counts, identical `I(a) = [0, 3)`, identical `F_a = [0, 1, 2]`, and
  identical BWT columns `L_1, L_2` on the entire prefix `[0, n - 4)` (distance **`n - 6`** from
  `I(a)`), differing only by a 3-cycle at `[n-4, n-3, n-2]` (`[c, d, b]` vs `[b, c, d]`), yet
  flipping `rho_a` between opposite 3-cycles `[2, 0, 1]` and `[1, 2, 0]`.
- **Extended-BWT single-transposition pair (`L_1(m)` vs swapping only `[n-4, n-3]`):** identical
  everywhere except ONE adjacent transposition at distance **`n - 6`** from `I(a)`, yet changing
  `rho_a` from 3-cycle `[2, 0, 1]` (`b(rho_a) = 2`) to 1+2-cycle `[0, 2, 1]` (`b(rho_a) = 3`).

Combined with `aacabab` vs `aacacab` (same `rho_c`, different `H(P)` / `F_a`) and Dot's `aabbcc`
vs `aaccbb` (same `H(P)` and same `{rho_c}`, different emission), this completes the three-tier
informational and locality separation between boundary links `H(P)`, depth-1 routing `{rho_c}`,
and exact emission.

---

## 3. Held-Out Wikidata Census and Pricing (Q3, Q4, Q5)

Crate: `#![forbid(unsafe_code)]`, public `mibz2` API only, `cargo fmt --check` and
`cargo clippy --all-targets --release -- -D warnings` clean. Corpus: `wikidata.bz2` rebuilt from
`origin/bench-data` `a0692452`, SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; 116 held-out Open blocks
(blocks `117..232`, byte-identical admission to `derived-column-rle-constructor` and `#2525`).
Executed in 4 deterministic shards (`0..29`, `29..58`, `58..87`, `87..116`) merged via `merge` with
full E0 enforcement and row-for-row exactness checks on every block, every active byte (`10,259`
sections), and every target trigram (`1,856` `(block, trigram)` pairs): **0 mismatches**.

### E0 Consistency Gate: PASS
- `blocks = 116` (all single-cycle primitive)
- `sum n = 104,398,845` (exact match)
- `sum k (top_3gram) = 2,831,933` (exact match)
- `sum r_D (top_3gram) = 741,399` (exact match)
- `sum r(L) = 7,508,693` (exact match; `7,508,577` `L`-run boundaries)
- Theorem 1 exact on `116/116` blocks (`sum_c (r(L_c) - 1) = 26,556,953 = sum_tau alph(chain(tau))`,
  mean `3.537` distinct letters per `L`-run boundary).
- Theorem 2 exact on `10,259/10,259` depth-1 sections (`1,086,320` exact label merges).

### Q3 — Depth-1 Routing Layer Census (`data/heldout_blocks.tsv`)

| quantity | 116-block total | vs `r(L)` / `n` | per-block min | median | max |
|---|---:|---|---:|---:|---:|
| `n` | `104,398,845` | `1.0000 n` | `899,867` | `900,000.0` | `900,000` |
| `r(L)` | `7,508,693` | `0.0719 n` | `47,936` | `53,927.5` | `179,972` |
| active alphabet `sigma` | `10,259` | mean `88.44` | `79` | `87.0` | `97` |
| `sum_c r(L_c)` (all depth-1 runs) | **`26,567,212`** | **`3.538× r(L)`** (`0.2545 n`) | `181,854` | `208,351.5` | `408,388` |
| `sum_c b(rho_c)` (unlabelled routing bands) | **`25,480,892`** | **`3.394× r(L)`** (`0.2441 n`) | `174,874` | `201,089.5` | `407,643` |
| `sum_c sigma_c` (all depth-1 vocabularies) | `18,560,110` | `2.472× r(L)` | `125,416` | `139,897.5` | `365,406` |
| target `|C| = |I(w[0])|` | `15,667,773` | `0.1501 n` | `125,580` | `135,122.5` | `148,464` |
| target `r(L_C)` | `925,000` | `0.1232 r(L)` | `5,642` | `6,878.5` | `18,500` |
| target `b(rho_C)` | `863,606` | `0.9336 r(L_C)` | `4,948` | `6,415.0` | `17,660` |
| target `sigma_C` | `375,160` | `0.4056 r(L_C)` | `2,472` | `2,802.0` | `8,567` |

Per-block `sum_c r(L_c) / r(L)` spans `[2.269, 4.142]` (median `3.794`); `sum_c b(rho_c) / r(L)`
spans `[2.265, 4.033]` (median `3.658`). Unlabelled band merging removes only `4.09%` of bands
globally (`6.64%` on target `C`).

### Q4 — All-`sigma` Acquisition of `{rho_c}_{c in Sigma}` (Frozen Gate D1: `<= 0.50 n`)

| method | exact steps | `/ n` | `/ r(L)` | vs D1 (`<= 0.50 n`) |
|---|---:|---:|---:|---|
| Full cycle walk (inversion; yields `{rho_c}` + emission) | `104,398,845` | `1.0000 n` | `13.90×` | baseline |
| `S_hop` (`sigma` separate hop eliminations `L -> I(c)`) | `6,159,812,766` | `59.0027 n` | `820.36×` | baseline |
| `S_sub` (`sigma` separate sub eliminations `L -> I(c)`) | `1,352,633,519` | `12.9564 n` | `180.14×` | baseline |
| `H1_run_hop` (run-balanced binary halving, labelled) | `194,024,339` | `1.8585 n` | `25.84×` | FAIL |
| `H1_run_sub` (run-balanced binary halving, labelled) | `141,771,280` | `1.3580 n` | `18.88×` | FAIL |
| `H2_row_hop` (row-balanced binary halving, labelled) | `159,757,240` | `1.5303 n` | `21.28×` | FAIL |
| `H2_row_sub` (row-balanced binary halving, labelled) | `131,488,729` | `1.2595 n` | `17.51×` | FAIL |
| `H3_unlab_run_hop` (run-balanced, unlabelled merge) | `191,067,519` | `1.8302 n` | `25.45×` | FAIL |
| `H3_unlab_run_sub` (run-balanced, unlabelled merge) | `139,023,691` | `1.3317 n` | `18.52×` | FAIL |
| `H3_unlab_row_hop` (row-balanced, unlabelled merge) | `157,992,414` | `1.5134 n` | `21.04×` | FAIL |
| **`H3_unlab_row_sub` (best: row-balanced, unlabelled merge)** | **`129,403,259`** | **`1.2395 n`** | **`17.23×`** | **FAIL (`STOP`)** |

Per-block `H3_unlab_row_sub / n` spans `[0.9716, 2.3434]` (median `1.1081`; only `3/116` blocks
dip slightly below `1.00 n`, none below `0.97 n`).

Level-by-level band inflation (`data/halving_levels.tsv`, `H3_unlab_run_sub`):

| depth | active bands (`vs r(L)`) | substitution steps at depth |
|---:|---:|---:|
| 0 | `7,508,693` (`1.00×`) | `10,285,744` |
| 1 | `8,833,197` (`1.18×`) | `14,180,744` |
| 2 | `10,322,335` (`1.37×`) | `17,011,971` |
| 3 | `12,572,363` (`1.67×`) | `22,987,217` |
| 4 | **`14,846,570` (`1.98×`)** | `22,658,726` |
| 5 | `14,235,064` (`1.90×`) | `15,640,971` |
| 6–14 | tail to `25.48M` leaves | `36,258,318` |

Schur-complement binary alphabet halving cuts naive `sigma`-separate eliminations by `10.5×`
(`E_sub`) and `39.0×` (`E_hop`), yet fails D1 decisively (`1.24 n > 0.50 n`) because multi-letter
`Lambda`-chains duplicate across every alphabet split, peaking at `1.98× r(L)` active bands at
depth 4 before expanding to `3.39× r(L)` leaf bands.

### Q5 — Single-Context Factored Acquisition (`L -> C -> W`) & Multi-Context Amortisation

Single target `W = I(top_3gram) subseteq C = I(w[0])` (frozen gate D2: `<= 0.90× direct`):

| route | `E_hop` steps (`vs direct`) | `E_sub` steps (`vs direct`) | D2 (`<= 0.90×`) |
|---|---:|---:|---|
| Direct `L -> W` | `24,287,113` (`1.0000×`, `0.2326 n`) | `13,335,868` (`1.0000×`, `0.1277 n`) | baseline |
| Factored `L -> C -> W` (labelled at `C`) | `20,193,811` (`0.8315×`; `17.88M + 2.32M`) | `12,791,713` (`0.9592×`; `10.44M + 2.35M`) | PASS hop / FAIL sub |
| **Factored `L -> C -> W` (unlabelled at `C`)** | **`19,975,403` (`0.8225×`; `17.88M + 2.10M`)** | **`12,625,710` (`0.9467×`; `10.44M + 2.18M`)** | **PASS hop / FAIL sub** |
| Literal row-walk restriction (`L -> C + |C|`) | `33,546,133` (`1.3812×`) | `26,111,699` (`1.9580×`) | FAIL |

Multi-context amortisation across the top `K` distinct trigrams `W_1, ..., W_K subseteq C = I(w[0])`
(`116/116` blocks have `>= 16` trigrams in `C`; [`data/multi_context_summary.tsv`](data/multi_context_summary.tsv)):

| `K` | Direct `E_hop` | Factored unlab `E_hop` (`ratio`) | Direct `E_sub` | Factored unlab `E_sub` (`ratio`) |
|---:|---:|---:|---:|---:|
| 1 | `24,287,113` | `19,975,403` (**`0.8225×`**) | `13,335,868` | `12,625,710` (`0.9467×`) |
| 2 | `57,607,641` | `23,606,121` (**`0.4098×`**) | `26,535,759` | `14,704,938` (**`0.5542×`**) |
| 4 | `144,250,319` | `34,726,227` (**`0.2407×`**) | `57,327,060` | `21,141,859` (**`0.3688×`**) |
| 8 | `350,295,698` | `63,126,693` (**`0.1802×`**) | `119,132,096` | `34,532,473` (**`0.2899×`**) |
| 16 | `901,541,187` | `141,845,607` (**`0.1573×`**) | `245,087,147` | `63,483,151` (**`0.2590×`**) |

Break-even crossover: **`K* = 1` in `E_hop`** (`116/116` blocks `< 1.00×`) and **`K* = 2` in
`E_sub`** (`0.5542×` at `K = 2`, reaching `0.2590×` — a `3.86×` step reduction — at `K = 16`).

---

## 4. Scope, Caveats and Next Question

- **Scope:** Exact theorems and discrete operation counts only; no timings, no cache/branch
  modelling, no production decoder or constructor claim. The D1 STOP applies specifically to
  band-elimination / Schur-complement binary alphabet halving acquisition of the **entire**
  depth-1 routing layer `{rho_c}_{c in Sigma}` from `L`; it is not a universal lower bound over
  all computational models. The Q2.2 locality families are finite verified counterexamples to
  local-window rules of radius `< n - 6`, not universal work lower bounds.
- **Informational sufficiency vs economical acquisition:** The Return-Boundary Theorem proves
  that `{H(P)} + {rho_c}_{c in Sigma}` suffices informationally for the entire canonical family,
  but acquiring `{rho_c}_{c in Sigma}` in band space costs `1.24 n` band-elimination steps (and
  produces `3.39× r(L)` bands) without emission — strictly worse than a single `n`-step full
  walk. By contrast, acquiring a **single** depth-1 routing map `rho_C` (`0.100 n` sub steps,
  `0.115× r(L)` unlabelled bands) and restricting it in band space (`C -> W_j`) saves `45%–74%`
  of elimination steps across `K = 2..16` contexts sharing first letter `w[0]`.
- **Smallest distinct next question (open, not taken):** For a multi-context or adaptive
  constructor targeting `K >= 2` contexts inside a shared first-letter section `C = I(w[0])`, can
  a **single-letter factored constructor** (`L -> C` once in `0.10 n` band steps, then `C -> W_j`
  in `~0.02 n` steps each) combine with a shared dictionary / word-spelling pass to beat single-context
  `v4d` on total `C + E`?
