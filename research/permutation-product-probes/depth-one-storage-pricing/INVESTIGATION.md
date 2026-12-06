# Investigation record: `depth-one-storage-pricing`

- **Investigation:** `permutation-product-discovery--depth-one-storage-pricing`, mechanism
  `depth-one-interval-tree-storage`. Lead 5 of the
  [derived-BWT campaign](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md).
- **Frozen registration:** [`registration.md`](registration.md), commit `444bdb76716e` on base
  `origin/master` `45d083191ea4`, SHA-256
  `5ec26cf8804bf90216871f11f785a1a3d2c8c650720fd8ba4b6e624eceb70451`, pushed before any code or data.
- **Kind:** representation pricing (bytes) and an on-demand rebuild witness. No constructor of
  `L_C` from `L`, no production change, no catalogue row.
- **Source pins:** frozen census and timing run from `src/main.rs` SHA-256
  `367cc92fa6adec6e86038d18b3f242f5b04aa5e63098b78cf7c9c67d10061f83` (commit `61ea7c2a4d`);
  the descriptive run adds two control arms only (`data/descriptive_run_source.sha256`).
  `#![forbid(unsafe_code)]`, public `mibz2` API, `cargo fmt --check` and
  `cargo clippy --release -- -D warnings` clean. Data and manifest in [`data/`](data/SHA256SUMS).
- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452` with `bench/wikidata.py`,
  SHA-256 `82f65ace…29915` (the build's lbzip2 cross-check was shimmed to `bzip2 -dc` because
  lbzip2 was not installable; libbzip2 and every mibz2 path still checked each block and the corpus
  SHA-256 matched). 116 held-out admitted blocks, `sum n = 104,398,845`.

## Verdict (frozen rule): **PASS**, with two binding scope notes

| gate | frozen condition | result |
|---|---|---|
| E0 | `REC = DIRECT` on every row of every `D2` and `D3` column, 116 blocks; census reproduces `sum |C| = 15,667,773`, `sum r(L_C) = 925,000` | **PASS**: 0 mismatches over 7,653 bigram and 47,702 trigram columns (15.67M rows each family) and every `TopK` column; both census totals exact |
| B | `S_depth1(D3) <= 0.75 x S_table(D3)` | **PASS**: 19.568 MB against 42,167 MB (`0.0005x`) |
| R | `REC(D2 u D3) <= 0.50 x bwt::walk`, same run, valid control | **PASS**: 739.9 ms against 2,334.4 ms (`0.317x`); control max/min `1.095` |

**Scope note 1 — gate B is won by the dictionary, not by routing.** The frozen byte model spells
each table's distinct return words. A rare context's return words span most of the block (a
one-row context's word is the whole 900 kB text), so `Dict(D3)` totals 42.1 GB. The comparison
that does not depend on that charge is routing alone, and it still favours the depth-one store
clearly: `R(C) + T(D3) = 5.774 MB` against `sum R(W) = 34.149 MB` over the 47,702 trigram columns
(`0.169x`), and `5.595 MB` against `28.719 MB` for the bigram columns (`0.195x`). For the
practically relevant few-context case, the stored pair (routing plus dictionary) is already
smaller than one table: Top1 `0.698x` overall (per block `0.564..0.767`, median `0.714`), so
`K* = 1` on all 116 blocks; Top16 `0.019x`.

**Scope note 2 — gate R's registered control is the plain one-lane walk.** The same-harness
descriptive run (7 repeats, CPU 1) adds the shipped segmented walk `walk_fast` and the `TVector`
build:

| arm (116 blocks, median total) | ms | vs `walk` | vs `walk_fast` |
|---|---:|---:|---:|
| `walk` (frozen control) | 2,212.9 | 1.000 | 2.44 |
| `walk_fast` (segmented lanes) | 906.1 | 0.410 | 1.000 |
| `build_tvector` | 103.9 | 0.047 | 0.115 |
| `REC` every `D2` and `D3` column | 754.1 | 0.341 | **0.832** |
| `REC` Top16 trigram columns | 406.6 | 0.184 | 0.449 |
| `REC` Top1 trigram column | 280.2 | 0.127 | 0.309 |

The descriptive run's walk control is order-sensitive (max/min `1.469`, alternate repeats
1.7 s and 2.3 s) and so **invalid as a frozen cell**; it is reported only to bound the claim.
Rebuilding the whole depth-three family from a stored `L_C` costs about 83% of the shipped
segmented walk of the whole block, so it is not a cheap substitute for decoding; rebuilding the
few columns a router uses (Top1..Top16) costs 31–45%. The rebuild is dominated by one `|C|`-step
walk of the `C` cycle (Top1 already pays 0.31x); each further family adds one linear pass and
adjacent-sequence comparisons.

## What was built and checked

- **`DIRECT` (ground truth):** for a family of disjoint context intervals, one pass over text
  positions gives each row's forward return distance and successor; adjacent rows of a context
  share a return word iff distances agree and the circular LCP covers the distance. Codes number
  the classes in row order; `L_X` at a row's successor is the row's code.
- **`REC` (from `L_C` only):** stable `FL_C` and outgoing codes `F_C` from `L_C` by counting; one
  walk of the `C` cycle records codes in cycle order (doubled to avoid wrap tests) and each row's
  cycle position; a family pass turns consecutive `W`-visits into excursion ranges; adjacent rows'
  code sequences are compared exactly; codes are numbered in row order. No spelling, hash or text.
  This is the [depth-one reconstruction](../../../docs/journal/2026-12-05-algebra-of-computational-structures/depth-one-reconstruction-check.md)
  construction at Wikidata scale, previously checked only on necklaces up to length 10.
- **Census (116 blocks):** `c* = '"'` (byte 34) on every block; `sum |C| = 15,667,773`,
  `sum r(L_C) = 925,000`, `sum sigma_C = 375,160`; `R(C) = 5.560 MB`, `Dict(C) = 13.794 MB`.

## Observation outside the gates

`L_C` plus `Dict(C)` (19.36 MB with the bit-level byte model) is a complete representation of the
blocks: walking the `C` cycle and emitting each row's outgoing word spells the text, one integer
fixing the rotation. It is `0.185x` raw `L` (104.40 MB) and `0.737x` run-coded `L` (26.28 MB) under
the same model, and by E0 it also carries every deeper column to depth three. This is a size
statement only; acquiring `L_C` from `L` is the open constructor question (lead 4 and the
`depth-one-routing-acquisition` STOP), and nothing here prices it.

The all-letter depth-one family (6,802 MB) is dictionary-dominated in the same way as `D3` and
is not a useful store under this model.

## Next question

Not opened here as a claim. For a router whose contexts share a first letter, a stored `L_C`
costs less than the first table and every further table is close to free in bytes; the remaining
price is one `|C|` walk per rebuild (0.31x the shipped walk on Wikidata). Whether a decoder can
**acquire** `L_C` for less than that walk saves is the binding acquisition question already held
under lead 4 (`derived-acquisition-by-composition`); a constructor that produces `L_C` should be
priced against this receipt's `R(C) + Dict(C)` and the Top1 rebuild time.
