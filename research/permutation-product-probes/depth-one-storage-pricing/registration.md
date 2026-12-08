# Registration: depth-one columns plus the interval tree as a stored representation

Frozen on 6 December 2026 on `origin/master` `45d083191ea4b7a9f378251ff1863f4bd48c8c2b`, before
any implementation, census or timing. Investigation
`permutation-product-discovery--depth-one-storage-pricing`, mechanism
`depth-one-interval-tree-storage`. Lead 5 of the
[derived-BWT campaign](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md).

Representation pricing and on-demand reconstruction only: no constructor of `L_C` from `L`, no
production `src/` change, no `frontier/atlas/catalog.json` edit, no workstation queue or spending.

## Question

Depth-one columns plus the ordered interval tree determine every deeper canonical column
([construction](../../../docs/journal/2026-12-05-algebra-of-computational-structures/depth-one-columns-and-context-family-reconstruction.md),
[independent check](../../../docs/journal/2026-12-05-algebra-of-computational-structures/depth-one-reconstruction-check.md)).
On the 116 held-out Wikidata blocks, is the stored pair (one depth-one column `L_C`, its return-word
dictionary, and the interval tree of the contexts inside `C`) smaller than per-context routing
tables for the same contexts, and does rebuilding the deeper columns on demand from the stored
`L_C` cost little enough, against decoding the block, to make the stored pair a usable substitute?

## Premises and non-overlap

- The prior investigation `depth-one-routing-acquisition` (STOP for all-sigma acquisition) counted
  **acquisition** steps from `L` in unlabelled band space, including single-letter factored
  `L -> C -> W`. It priced no bytes, no dictionaries and no label-aware reconstruction from a
  stored `L_C`. Its held-out census (`|C| = 15,667,773`, `r(L_C) = 925,000`,
  `sum_c r(L_c) = 26,567,212`) is an E0 consistency target here.
- Live hold `permutation-product-discovery--derived-acquisition-by-composition` (lead 4) prices
  building `D_w` and deriving inside it. This investigation takes `L_C` as already stored and
  prices storage and the `C -> W` rebuild only; it builds no `L_C` from `L` and makes no
  acquisition claim.
- `derived-column-routing` (PASS) priced one coded column on `I(top_3gram)` for routing speed.
  That receipt's `dict_B` dominated the full footprint (25.5 MB of 36.8 MB); the dictionary is
  therefore charged on both sides here.

## Corpus and sections

- `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452` via `bench/wikidata.py`, SHA-256
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; the 116 held-out
  Open-admitted primary blocks (admitted blocks `117..232`), loaded byte-identically to
  `depth-one-routing-acquisition` (its `load_admitted`, copied with `open_core.rs`).
- Per block: `c* = w[0]` of the block's most frequent trigram (ties: smallest bytes), as in the
  prior Q5; `C = I(c*)`.
- Context families inside `C`, each a contiguous row interval of `C`:
  - `D2`: every nonempty bigram section `I(c* x)`;
  - `D3`: every nonempty trigram section `I(c* x y)`;
  - `TopK`, `K in {1, 2, 4, 8, 16}`: the `K` largest trigram sections in `C` (ties: smaller bytes).
- Every derived column uses the canonical code order (complete return words `r . w`, primary-row
  rule of the extended theory; the blocks are single-cycle primitive).

## Frozen byte model (bits, applied identically to every section `X`)

For a section `X` with `|X|` rows, derived column `L_X` with `r_X` maximal runs and `sigma_X`
distinct return words, write `b(m) = ceil(log2(m + 1))`:
- **Routing** `R(X) = r_X * (2 b(|X|) + b(sigma_X))`: one band per run (source start, destination
  start, code), enough for `LF_X`, `FL_X` and the code.
- **Dictionary** `Dict(X) = 8 * (sum over distinct return words of their spelled length) +
  32 * sigma_X`: spelled bytes plus one u32 offset per word.
- **Tree** `T(F) = 2 * b(|C|) * (number of contexts in family F)`: each context's `[lo, hi)` in `C`.

Compared stores for a family `F` inside `C`:
- `S_table(F) = sum_{W in F} (R(W) + Dict(W))`;
- `S_depth1(F) = R(C) + Dict(C) + T(F)`.

Descriptive references (not gated): `L` itself (`8 n` bits), run-coded `L`
(`r(L) * (8 + b(n))` bits), and the all-letter depth-one family
`sum_c (R(I(c)) + Dict(I(c)))` against `S_table` of all trigram sections in the block.

## Reconstruction (on demand, from stored `L_C` only)

`REC`: from `L_C` alone compute stable `LF_C`, `FL_C` and each row's outgoing code `F_C`; walk the
`C` cycle once forward, recording the code sequence in cycle order and each row's cycle position;
for every context `W` in the family, its excursions are consecutive cycle ranges between
`W`-visits; number `F_W` in row order by comparing adjacent rows' code sequences
(`F_W[j] = F_W[j-1] + [s(j) != s(j-1)]`, exact comparison), and set `L_W` at each row's forward
`W`-successor to `F_W` of the row. No spelling, hash-only equality or text access.

`DIRECT` (ground truth only, untimed): `L_W` spelled from the block's text and suffix array.

## Gates and decision rule

- **E0 (exactness, all-or-nothing):** `REC` output equals `DIRECT` for every context of `D2` and
  `D3` on all 116 blocks, and the census reproduces `sum |C| = 15,667,773` and
  `sum r(L_C) = 925,000`. Any mismatch stops timing and is recorded as the result.
- **B (bytes):** `S_depth1(D3) <= 0.75 x S_table(D3)` summed over the 116 blocks. Report the same
  ratio for `D2`, `D2 u D3` and each `TopK`, and the smallest `K*` with
  `S_depth1(TopK) <= S_table(TopK)`.
- **R (rebuild cost):** total single-thread wall time of `REC` for `D2 u D3` (every deeper column
  to depth three in `C`) `<= 0.50 x` the same-run total of `mibz2::bwt::walk` on the same blocks
  (building the `TVector` charged to neither side). Median of 5 interleaved, order-reversed
  repeats, pinned to one CPU; valid iff the walk control's per-block-total max/min `<= 1.25`, with
  one retry. Report `REC` for `TopK` too.
- **Verdict:** `PASS` iff E0, B and R; `SPLIT` iff E0 and B but not R (smaller, too dear to
  rebuild in place of decoding); `FAIL` iff E0 but not B (no storage advantage; R recorded as
  descriptive). A `FAIL` or `SPLIT` adds a dead-ends row naming the failed condition.

## Budget

Four active hours, one 2-vCPU VM, no workstation, no spending. Exploratory variants after the
frozen run are recorded as descriptive and do not change the verdict.
