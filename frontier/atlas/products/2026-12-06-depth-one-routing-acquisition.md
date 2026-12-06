# Acquiring depth-1 first-letter return permutations from the BWT: chain-alphabet blowup, Schur-complement halving STOP, and factored sub-section restriction

**Kind:** structural theorems + exhaustive extended-BWT checks + constructive finite obstructions
+ held-out Wikidata operation-count census. Diagnostics and mathematics only; zero timings; no
consumer benchmark; no `src/` or `frontier/atlas/catalog.json` edits.

**Investigation:** `permutation-product-discovery--depth-one-routing-acquisition` (mechanism
`depth-one-return-permutation-acquisition-and-alphabet-halving`).
**Frozen registration:** [`registration.md`](../../../research/permutation-product-probes/depth-one-routing-acquisition/registration.md)
at `d542167b9b568a81d2ab8a5e28a229177c8d2e08` (SHA-256 `a3a8090a…5ea550`), base `origin/master`
`72d51eab`. Record: [`INVESTIGATION.md`](../../../research/permutation-product-probes/depth-one-routing-acquisition/INVESTIGATION.md);
manifest `data/SHA256SUMS`. Corpus `wikidata.bz2` (SHA-256 `82f65ace…9915` from `origin/bench-data`
`a0692452`), 116 held-out Open blocks (`104,398,845` B, byte-identical admission to
`derived-column-rle-constructor` and `irreducible-chain-derived-runs`).

## Structural results (Q1–Q2, 0 failures)

1. **Sum-of-First-Letter-Runs Identity:** For every extended BWT column `L` over active alphabet
   `Sigma` (primitive, non-primitive `x^q`, multi-cycle, copies included),
   `sum_{c in Sigma} (r(L_c) - 1) = sum_{tau in Bnd(L)} alph(chain(tau))`,
   where `alph(chain(tau))` counts distinct `F`-letters whose interior `int(I(c))` is entered by
   the `Lambda^-1`-chain of `L`-run boundary `tau`. Checked with `0` failures over `18,225`
   exhaustive/seeded columns (`{0,1}` `n <= 12`, `{0,1,2}` `n <= 8`, 200 seeded `sigma in {4,6,8}`)
   and `116/116` held-out Wikidata blocks (`26,556,953 = sum alph`, mean `3.537` letters/boundary).
2. **Unlabelled Routing-Band Identity (separating `rho_W` from `L_W`):** Under the canonical
   complete-return-word order `r · w` (bare `r` fails whenever `w` exceeds a letter inside `r`),
   the maximal slope-`+1` band count of the unlabelled first-return permutation `rho_W = LF_W` is
   `b(rho_W) = r(L_W) - #{alpha in [0, sigma_W - 1) : last_{L_W}(alpha) + 1 = first_{L_W}(alpha + 1)}`.
   Checked with `0` failures over `45,442` exhaustive/seeded depth-1 sections (`15,623` merges) and
   `10,259/10,259` Wikidata depth-1 sections (`1,086,320` merges).
3. **Alphabet-Subset Union Bound & Schur-Complement Closure:** For any nonempty `U subseteq Sigma`,
   `A_U = union_{c in U} I(c)` satisfies `r(L_{A_U}) <= r(L) + |U| - 1` (`0` failures over `88,282`
   subsets; max excess `+1`) and exact Schur-complement transitivity `LF_{A_U}|_{A_V} = LF_{A_V}`
   for all `V subseteq U` (`0` failures over `94,302` pairs + all `116` Wikidata blocks). For
   `|U| >= 2`, bare `U`-return words are not in general prefix-free (`774` counterexamples, e.g.,
   `aa < ab < ac` for `U = {a, c}`), yet unlabelled band elimination remains exact.
4. **Constructive `sigma`-Factor Blowup (tight to constant `1.00`):** De Bruijn staircase family
   `T(sigma)` (`k = 128`, verified `sigma = 3..20`) achieves at `sigma = 20` (`n = 2,688`):
   `r(L) = 135` (`5.0%` of `n`), yet `sum_c r(L_c) = 2,282` (`16.90× r(L)` = `84.5%` of `sigma`)
   and unlabelled `sum_c b(rho_c) = 2,281` (`16.90× r(L)` = `84.9%` of `n`). Separating `L` into
   `{rho_c}_{c in Sigma}` (forgetting interleaving) inflates compressed routing size by `Theta(sigma)`
   even after unlabelled band merging.
5. **Global-Dependence Locality Obstruction for `rho_c`:** Verified `200` primitive pairs
   (`m = 2..201`, `n = 3m + 9`, `E_1 = a b d^m`, `E_2 = a c d^m`, `E_3 = a b b d^{m+1}`) with
   identical counts, `F_a = [0,1,2]` and `L` on `[0, n - 4)` (distance `n - 6` from `I(a) = [0, 3)`)
   flipping `rho_a` between opposite 3-cycles, plus `200` single-adjacent-transposition extended-BWT
   pairs at `[n - 4, n - 3]` changing both cycle count and `b(rho_a)`.

## Held-out Wikidata census and pricing (116 blocks; E0 exact PASS)

E0 reproduced identically: `sum n = 104,398,845`, `sum k = 2,831,933`, `sum r_D = 741,399`,
`sum r(L) = 7,508,693` (`mean sigma = 88.44`), `0` permutation mismatches across `10,259` depth-1
sections and `1,856` `(block, trigram)` eliminations.

- **Output-size blowup of `{rho_c}_{c in Sigma}` (Q3):** `sum_c r(L_c) = 26,567,212`
  (**`3.538× r(L)`**, `0.2545 n`); unlabelled `sum_c b(rho_c) = 25,480,892` (**`3.394× r(L)`**,
  `0.2441 n`, merging only `4.09%`). Target `C = I(w[0])`: `|C| = 15,667,773` (`0.1501 n`),
  `r(L_C) = 925,000` (`0.1232 r(L)`), `b(rho_C) = 863,606` (`0.9336 r(L_C)`).
- **All-`sigma` acquisition of `{rho_c}_{c in Sigma}` (Q4, frozen rule D1 `<= 0.50 n`): STOP.**

| method | steps | `/ n` | `/ r(L)` | verdict |
|---|---:|---:|---:|---|
| Full cycle walk (inversion; yields `{rho_c}` + emission) | `104,398,845` | `1.0000 n` | `13.90×` | baseline |
| `S_hop` / `S_sub` (`sigma` separate eliminations) | `6.16B` / `1.35B` | `59.00 n` / `12.96 n` | `820×` / `180×` | baseline |
| `H1` / `H2` labelled binary alphabet halving (best `H2_row_sub`) | `131,488,729` | `1.2595 n` | `17.51×` | FAIL |
| **`H3_unlab_row_sub` (best: row-balanced, unlabelled merge)** | **`129,403,259`** | **`1.2395 n`** | **`17.23×`** | **STOP (`2.48×` D1)** |

Schur-complement binary alphabet halving slashes naive `sigma`-separate eliminations by `10.5×`
(`E_sub`) and `39.0×` (`E_hop`), yet exceeds full inversion (`1.00 n`) because multi-letter chains
duplicate across splits (peaking at `14.85M = 1.98× r(L)` active bands at depth 4). Informational
sufficiency of `{H(P)} + {rho_c}` does not yield economical all-`sigma` routing acquisition in
band space.

- **Single-letter factored acquisition `L -> C -> W` & multi-context amortisation (Q5, D2 `<= 0.90×`):**
  - At `K = 1` (`W = I(top_3gram)`): factored unlabelled `L -> C -> W` **passes D2 in `E_hop`**
    (`19.98M` vs `24.29M` = **`0.8225×`**, `116/116` blocks `< 1.00×`) and **misses D2 in `E_sub`**
    (`12.63M` vs `13.34M` = **`0.9467×`**, `116/116` blocks in `[0.924, 0.964]`). Literal
    row-walk restriction (`L -> C + |C|`) loses decisively (`1.38×` hop, `1.96×` sub).
  - Across `K = 1, 2, 4, 8, 16` top trigrams inside `C = I(w[0])` (`116/116` blocks): factored
    unlabelled `E_sub` ratio drops from `0.9467×` (`K=1`) to **`0.5542×` (`K=2`)**, `0.3688×`
    (`K=4`), `0.2899×` (`K=8`), and **`0.2590×` (`K=16`)** (`E_hop`: `0.8225× -> 0.1573×`).
    Break-even is `K* = 1` (`E_hop`) and `K* = 2` (`E_sub`).

## Disposition and next question

Theorems, finite obstructions and held-out pricing settled; **STOP** recorded for all-`sigma`
band-elimination / Schur-complement binary alphabet halving acquisition of `{rho_c}_{c in Sigma}`
(distinguished from `H(P)` boundary links and exact emission). Open, not taken: whether a
**single-letter factored multi-context constructor** (`L -> C` once at `0.100 n` sub steps, then
`C -> W_j` in `~0.02 n` steps for `K >= 2` contexts sharing `w[0]`) plus shared word spelling can
beat `v4d` on total `C + E`.
