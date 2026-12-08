# Investigation: the needed first-letter columns through one union root

Append-only record of `permutation-product-discovery--union-root-acquisition` (mechanism
`target-union-root-elimination-split`), session `7b2c5b23e7a4`, acquired 7 December 2026 23:11Z.
Frozen registration: [`registration.md`](registration.md), commit `9e2eb9ed`, before any code or
data. Draws on `permutation-product-discovery--derived-acquisition-by-composition` at `c9aa8afb`.

## Method

`src/engine.rs` and `src/open_core.rs` are byte-identical copies of
`derived-acquisition-by-composition/src/` at `origin/master` `42b7c1b8` (checked with `cmp`).
`src/main.rs` copies that probe's `Block` verbatim and adds: interval-set merging, local
coordinates of a child set inside a parent set, a brute-force first return of `LF` to an interval
set (`expected_set`), and the three arms. Every elimination is verified row for row against
`expected_set` in each metric it is computed in; for a single interval `expected_set` is also
asserted equal to the copied `Block::expected`.

**Corpus.** `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452` with
`bench/wikidata.py build` (431 blocks, 0 windows failed; libbzip2 and lbzip2 checks), SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. Admitted 233, held out the
last 116.

**Implementation details fixed before the full run (not definitions).**
- Target sets are passed with touching intervals merged: the copied engine splits bands at every
  interval end, so an unmerged boundary inside a set would add spurious splits. Adjacent letters
  in `U` therefore form one interval of `A_U` (mean 8.16 intervals for 12.01 letters).
- **Deviation from the registration's "`E_hop` reported alongside".** The copied
  `eliminate_hop` asserts a single target interval, so `E_hop` is undefined for `A_U` and for any
  multi-letter halving node. It is computed for `S_U` and its second stage (needed for gate E1)
  and not for `F_U`/`H_U`. The verdicts use `E_sub` only, as registered.

**Process note.** A 4-block smoke run (`--range 0 4`) from the uncommitted probe was read before
the full run, to check the build. The decision rules were already frozen at `9e2eb9ed`; no code or
rule changed afterwards. The census ran from commit `d79d4723` (4 threads, 1 min 29 s wall, not a
measurement).

## Results (`data/heldout_blocks.tsv`, `data/summary.txt`, `data/SHA256SUMS`)

Gates: **E0 PASS** (`Σn = 104,398,845`, `Σr(L) = 7,508,693`); **E1 PASS** (separate-root route
reproduces `first_letter(16)` exactly: `191,734,439` `E_sub`, `386,575,556` `E_hop`); **E2 PASS**
(0 mismatches; every product verified).

`|U|` = 12.01 letters on average (11–13); `A_U` covers `0.5050 n` rows and its column has
`0.2198 r(L)` bands.

| roots `{I(c)}_{c∈U}`, `E_sub` | steps | `/ n` | `/ S_U` |
|---|---:|---:|---:|
| `S_U` separate eliminations from `L` | 166,724,337 | 1.5970 | 1 |
| `E(L → A_U)` alone | 8,669,555 | 0.0830 | 0.052 |
| `F_U` union root, flat split | 76,856,916 | 0.7362 | 0.4610 |
| **`H_U` union root, row-balanced halving (primary)** | **32,830,835** | **0.3145** | **0.1969** |

**U1 PASS:** `H_U / S_U = 0.1969` (threshold `≤ 0.50`); per block `[0.164, 0.232]`, median `0.197`,
so every block passes. Halving step mass by level (level 0 is `L → A_U`): `8.67M, 4.01M, 5.01M,
6.60M, 7.01M, 1.53M`.

| 16 widest 4-gram targets, `E_sub` | roots | second stage | total | `/ n` |
|---|---:|---:|---:|---:|
| `S_U` (= earlier `first_letter(16)`) | 166,724,337 | 25,010,102 | 191,734,439 | 1.8366 |
| `F_U` | 76,856,916 | 25,010,102 | 101,867,018 | 0.9757 |
| **`H_U`** | 32,830,835 | 25,010,102 | **57,840,937** | **0.5540** |

**U2 PASS:** `0.5540 n ≤ 1.00 n`; `0.3027×` the earlier `tree(16)` and `0.3017×`
`first_letter(16)`. The second stage costs the same from every route.

## Interpretation

The earlier take found that a root elimination's cost is the cost of eliminating the target's
complement, about `0.12–0.13 n` per first letter whatever the letter. Here eliminating the
complement of *half* the rows (`A_U`) costs `0.083 n`, less than one single-letter root. Halving
`A_U` then pays only for separating the 12 needed letters from each other (`0.23 n` over five
levels). The all-`σ` halving STOP (`1.26 n`) paid to separate all 88 letters; restricting the
alphabet to the letters the targets need removes most of that, and the separate eliminations
(`S_U`) repeated the shared complement 12 times.

## Scope and what this does not show

- Exact operation counts in the registered band-elimination model; interval discovery and
  spelling `η` uncharged; steps are not time.
- Against the campaign's binding baseline (lead 0r: Open's `13.53M` edges on these blocks),
  `57.84M` substitution steps for the 16 columns are still `4.27×` Open's edges, and these steps
  displace no Open edge by themselves. This is a structural count about shared complement
  elimination, not a constructor variant and not an admissible saving under lead 0r.
- `E_hop` is not reported for the union arms (see the deviation above).

## Next

A target-driven multi-column root is cheap once the alphabet is restricted. The binding question
remains lead 0r: whether any such shared elimination can be paid inside the Open edges it
displaces (U_1-dominated residual), which these counts do not address.
