# Depth-one columns plus the interval tree as a stored representation

**Kind:** exact byte accounting, exact reconstruction check and operation counts; no timings, no
consumer benchmark, no `src/` or `frontier/atlas/catalog.json` edits. Campaign lead 5.

**Investigation:** `permutation-product-discovery--depth-one-interval-tree-storage` (mechanism
`depth-one-plus-interval-tree-representation`). **Frozen registration:**
[`registration.md`](../../../research/permutation-product-probes/depth-one-interval-tree-storage/registration.md)
at `799ab9831b684e4185c8eb62d2f435fded40dc07` (SHA-256 `cca34d07…6131ba`), base `origin/master`
`ee1c8875`. Record:
[`INVESTIGATION.md`](../../../research/permutation-product-probes/depth-one-interval-tree-storage/INVESTIGATION.md);
manifest `data/SHA256SUMS`; probe `src/main.rs` SHA-256 `62421ad5…0e377f`. Corpus `wikidata.bz2`
(SHA-256 `82f65ace…9915`, `origin/bench-data` `a0692452`), the 116 held-out Open-admitted blocks
(`104,398,845` B).

**Target / lever:** the pair (depth-one canonical columns `L_c`, ordered interval tree), which
determines every deeper canonical column, priced as stored bytes against per-context
`derived_select_rle_u8` routing tables (generalised field widths) and against `L`; on-demand
reconstruction priced by the theorem's literal construction and by the prior probe's labelled
`C -> W` band-elimination counts (imported, identity-checked).

## Exactness (E0 PASS)

- `sum n`, `sum r(L)` and 1,392 per-block values equal
  [depth-one-routing-acquisition](2026-12-06-depth-one-routing-acquisition.md)'s
  `heldout_blocks.tsv` (SHA-256 `a64fc595…7e4b6f`) with 0 mismatches.
- Every section computed by direct spelling passed contiguity of equal return words and
  `LF(L_W) = rho_W`.
- **Rebuilding `L_W` from `L_C` plus `W`'s interval alone matched direct spelling on all 1,856
  (block, trigram) targets** (top 16 trigrams inside `C = I(w[0])` on every block); excursions tile
  `C` exactly.
- Byte-formula cross-check against [derived-column-routing](2026-12-06-derived-column-routing.md):
  top-trigram routing `5,845,729` vs `5,847,585` B, dictionary `25,494,142` vs `25,498,728` B.

## Results (116 blocks)

| representation | bytes | / n |
|---|---:|---:|
| `L` (determines everything) | 104,398,845 | 1.000 |
| all-letter `sum_c T(I(c))` | 214,500,177 | 2.055 |
| full ordered interval tree, `2(n + m)` bits, `m = 0.561 n` | 40,741,191 | 0.390 |
| **all-letter pair (D2)** | **255,241,368** | **2.445** |
| letter `C`: routing `T` / decode-capable `T + D` | 21,466,529 / 36,761,211 | 0.206 / 0.352 |
| bigram `B`: routing / decode-capable | 8,024,721 / 29,807,321 | 0.077 / **0.286** |
| trigram `W`: routing / decode-capable | 5,845,729 / 31,339,871 | 0.056 / 0.300 |

| K | `R_K` = (T(C) + 8K) / Σ T(W_j) | `R'_K` decode-capable | literal ops per context / n | labelled `C -> W` sub per context / n |
|---:|---:|---:|---:|---:|
| 1 | 3.672 | 1.173 | 0.314 | 0.0225 |
| 2 | 2.147 | **0.557** | 0.309 | 0.0217 |
| 4 | 1.447 | 0.217 | 0.288 | 0.0268 |
| 8 | 0.948 | 0.091 | 0.271 | 0.0300 |
| 16 | **0.675** | 0.035 | 0.243 | 0.0329 |

Per-block `R_16` is `0.458–0.731` (116/116 `<= 0.75`).

## Verdict

**PASS under the frozen rule, narrowly: `K* = 16`, and D3 holds at `K*` through labelled band
elimination (`0.033 n` per context). D2 is dominated by `L` (`2.445 n`).**

- Stored routing for one letter is 3.7× one trigram table and pays only when 16 contexts inside
  one first-letter section are needed together. No current consumer needs more than one.
- The decode-capable crossover at `K = 2` comes from per-context dictionaries (a lower-ranked
  trigram's return words spell most of the block). Decoding needs only one decode-capable
  table, so this crossover has no decoding use either.
- The literal construction (`|C|` excursion steps plus comparisons, `0.24–0.31 n` per context)
  fails D3. Only band elimination on the stored bands is cheap.
- Holding `L_C` costs `L -> C` (`0.100 n` labelled sub steps, prior receipt) on top.
- The all-letter pair can never replace `L`: it is 2.4× larger, before its 64.6 n of per-letter
  dictionaries.
- Descriptive: dictionary bytes rise with context depth faster than routing bytes fall, so the
  bigram section has the smallest decode-capable footprint of the chain (`0.286 n`). It has 1.68×
  the trigram's anchors; no consumer claim is made.

## Smallest distinct next question

Is there a consumer that wants 16 or more contexts inside one first-letter section at once? Two
candidates are lanes started from distinct contexts and lead 6's context choice through the
composition tree. Only there can the stored single-letter column pay, net of `L -> C`. Until such
a consumer exists, depth-one storage stays a reconstruction theorem, not a decoder representation.
