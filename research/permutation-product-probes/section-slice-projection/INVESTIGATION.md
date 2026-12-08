# Investigation record: `section-slice-projection`

Investigation `permutation-product-discovery--section-slice-projection`, mechanism
`context-slice-projection-supply`. Frozen registration: [`registration.md`](registration.md)
(commit `15f8d749843a61b5045b17d36a1ea80ff77d4661`, SHA-256 `5550cc18…ed719be`), pushed before
any code or data. Counts and exact checks only; no timing. **Disposition: STOP (D1 fails);
D2 places the whole excess in unary chains, so the construction reduces to induction.**

## 1. Setup

- Crate: this directory, `#![forbid(unsafe_code)]`, public `mibz2` API only (`stream::Scanner`,
  `mtf::mtf`); `cargo fmt`, `cargo clippy --all-targets -D warnings` clean. Environment and binary
  hash in [`data/env.txt`](data/env.txt).
- Corpus: `wikidata.bz2` rebuilt from `bench-data` `a0692452` with `bench/wikidata.py build`,
  SHA-256 `82f65ace…c29915` checked; the 116 held-out primary blocks selected exactly as
  `derived-column-routing` (Open gate `r*64 >= n && r*100 < 21n`, split after 117).
- Single pass, about 3 s for all 116 blocks; a second run was byte-identical
  (TSV and log).

## 2. Checks before metrics

- **E0 (consistency): PASS.** `Σ k = 2,831,933`, `Σ r_D = 741,399` and `Σ σ_D = 422,571`
  equal the `derived-column-routing` census exactly; `0` rows outside cycles meeting `A`.
- **E1 (exactness): PASS.** `0` lemma failures and `0` partition failures on all 116 blocks and
  on 224 synthetic texts (random, run-heavy, word-like, and non-primitive `u^m`, lengths
  8..2000, alphabets 2..6, against a naive rotation-sort BWT). At every trie node the slice is
  contiguous, `LF` is order-preserving and maps each byte group of the slice onto one contiguous
  child, terminality is uniform per byte group, and `L[N(s)]` equals the projection of `L_D`.
  The constructed label partition equals the direct walk's on every block. Labels are
  prefix-free (no boundary without a differing byte).

## 3. Results (116 held-out blocks; per-block rows in [`data/heldout_blocks.tsv`](data/heldout_blocks.tsv))

| quantity | total | min | median | max |
|---|---:|---:|---:|---:|
| `k = \|I(w)\|` | 2,831,933 | 22,888 | 24,212 | 29,655 |
| `r_D` | 741,399 | 4,733 | 5,699.5 | 13,544 |
| runs of the slice `L[I(w)]` (MTF-readable, zero `LF`) | 46,584 | 128 | 402 | 1,012 |
| `Q` = slice pieces over all trie nodes | **16,322,911** | 101,177 | 125,037.5 | 257,515 |
| `T` trie nodes | 14,945,222 | 90,124 | 114,847.5 | 234,182 |
| `B` branching nodes | 174,599 | 1,020 | 1,320.5 | 3,392 |
| `Q_B` pieces at branching nodes | **1,552,288** | 9,945 | 11,349.5 | 30,204 |
| `U = T − B` unary nodes | 14,770,623 | | | |
| max label length (trie depth) | | 135 | 318.5 | 1,199 |

- **D1: FAIL.** `Q = 16,322,911 > 9,597,537` (`0.8 ×` v4d's `11,996,922` steps):
  `Q = 1.361 ×` v4d steps and `2.174 ×` its `7,509,132` initial nodes.
- **D2: `Q_B = 1,552,288 ≤ 9,597,537`** (`0.129 ×` v4d steps). All of the excess is unary
  chains: `U = 14.77M` of `T = 14.95M` nodes (98.8%), carrying `Q − Q_B = 14.77M` of the
  `16.32M` pieces (90.5%). Skipping a unary chain means knowing where an interval that stays
  inside single `L`-runs lands after many `LF` steps — the band composition that endpoint
  induction performs. Per the frozen rule the construction reduces to induction rather than
  replacing it.
- **Depth profile of `L_D`'s 741,283 run boundaries** (cumulative share whose labels first
  differ within the first `d` bytes): `d=1` 46,468 (6.27%), `d=2` 56,127 (7.57%), `d=3`
  56,132, `d=4` 56,138 (7.57%), `d=8` 333,751 (45.02%), `d=16` 553,430 (74.66%); the rest
  deeper (max 1,199). The prediction of 40–80% at depth 1 was wrong by an order of magnitude.

## 4. What it means

1. **The slice-projection lemma is exact and gives a new, information-preserving description
   of `L_D`:** every node of the backward context trie of `I(w)` is a contiguous last-column
   slice, and that slice *is* the projection of `L_D` onto labels with that suffix. `L_D` is the
   recursive interleave of these slices; no per-row `LF` walk is needed, only one `LF` per
   `L`-run piece.
2. **It does not beat elimination.** Interval pieces over the trie cost 1.36× v4d's steps,
   because the trie's nodes are almost all unary (one byte, one run): those chains are the
   spelling of the dictionary's distinct suffixes, not routing information.
3. **The routing information is small.** Branching nodes, where `L_D`'s partition is actually
   decided, cost 1.55M pieces, 13% of elimination. A construction that jumped unary chains in
   O(1) would pay `Q_B` plus one jump per chain; supplying those jumps is band composition,
   so the open lever is a cheaper *chain-jump* (composed run-to-run continuation), not a
   different traversal. Spelling the dictionary still reads every byte of every distinct
   word; that cost moves, it does not disappear (v4d pays it in `mat`).
4. **Upstream MTF supplies almost none of `L_D`.** The contiguous slice `L[I(w)]`, readable
   straight from the MTF stream, has 46,584 runs (6.3% of `r_D`) and decides 6.27% of `L_D`'s
   boundaries; bytes 2–4 add only 1.3 points (the bytes before the top trigram are nearly
   fixed by the JSON grammar), and half the boundaries need 5–16 bytes. Huffman codes the MTF
   symbols bijectively and adds no section information. Scoped negative: in the first-level
   derived column on Wikidata, upstream slices do not shortcut the walk below depth ~8.

## 5. Scope and caveats

- Operation counts, not time: an interval piece and an elimination step are different
  operations; neither number predicts wall time.
- `A = I(w)` without the primary-row anchor; that correction (+1 + δ) is held by
  `context-section-band-correspondence` / `induction-band-correspondence`.
- The band/run theorem and the information-theoretic upstream question are not re-examined
  here; this record supplies held-out counts for one construction.

## 6. Post-hoc addendum (not frozen; no verdict changes)

After the frozen run, the same binary plus a chain counter (all frozen columns re-produced
byte-identically, [`data/run_posthoc_chains.log`](data/run_posthoc_chains.log)) counted unary
chains (maximal paths of unary nodes): **471,070**, mean length 31.4 nodes. A construction with
O(1) chain jumps would therefore pay about `Q_B + chains = 2,023,358` operations, `0.169×` v4d's
steps: that is the size of the routing skeleton once spelling is separated from it. Whether a
chain jump can be supplied below band composition is the open question; nothing here
measures it.
