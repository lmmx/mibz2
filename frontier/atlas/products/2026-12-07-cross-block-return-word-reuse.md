# Cross-block reuse of derived-column return words: STOP

**Kind:** exact word-dictionary census on the 116 held-out Wikidata blocks. Zero timings; no
consumer benchmark; no `src/` or catalogue edits.

**Investigation:** `permutation-product-discovery--cross-block-return-word-reuse` (mechanism
`cross-block-return-word-dictionary`). **Frozen registration:**
[`registration.md`](../../../research/permutation-product-probes/cross-block-return-word-reuse/registration.md)
at `41906c58` (SHA-256 `69030234…3736a`), base `origin/master` `42b7c1b8`. Record:
[`INVESTIGATION.md`](../../../research/permutation-product-probes/cross-block-return-word-reuse/INVESTIGATION.md)
(one definitional deviation in the continuity gate, recorded before any metric was read); probe at
`a4d71a02` (`src/main.rs` SHA-256 `b2ea1b1b…16ae`; engine and Open admission copied verbatim from
`derived-acquisition-by-composition`); manifest `data/SHA256SUMS`. Corpus `wikidata.bz2` SHA-256
`82f65ace…9915` from `origin/bench-data` `a0692452`.

## Question

The `top_3gram` derived column's word dictionary (`|V| = 422,682`, the `25.50 MB` that dominates
derived-column routing's footprint) and its spelling (`0.128 n` even suffix-shared) are the
remaining terms of that line. Wikidata is a stream of similar JSON records. Does the previous
block, re-segmented at the current block's widest 3-gram `w`, already hold a material share of
the current block's words, beyond a far-block control?

## Exactness

Gate E reproduces the routing receipt exactly: `Σn = 104,398,845`; linear occurrences `2,832,044`
and distinct words `422,682`; cyclic occurrences `2,831,933` (`k_i`); and, unrequired,
`U_1 = 0.1697 n`.

## Result

| reference | `cov_bytes` | `cov_occ` | `cov_u1` |
|---|---:|---:|---:|
| **previous block (frozen)** | **0.0254** | 0.1691 | 0.0095 |
| four previous blocks (post hoc) | 0.1575 | 0.8027 | 0.0679 |
| block half the file away (control) | 0.0286 | 0.4164 | 0.0072 |

Frozen rule: MATERIAL iff `cov_bytes(prev) ≥ 0.25` and `≥ control + 0.10`. **STOP**
(`0.0254`; `−0.0032` against control).

## Mechanism

Held-out admitted blocks mostly alternate in file order with non-admitted blocks, so the block
just before a target usually shares no word with it (69 of 116). Same-kind neighbours do not
rescue the line: where the previous block is itself a target, coverage is 0.096 of the bytes, and
four previous blocks give 0.158. The words that recur are short separators' neighbourhoods (80% of
occurrences are found in the last four blocks), but 80.1% of dictionary bytes are single-use
words, and only 6.8% of those bytes recur within four blocks. The dictionary's weight is in
long words that are unique across blocks as well as within them.

## Disposition and next question

STOP, scoped to whole-word exact reuse at the widest 3-gram, four-block window, Wikidata. Together
with the November Rauzy-window and Zeta censuses (coordinates and `LF` shifts do not transfer),
cross-block structure now fails for word identity too. Open, not taken: whether *substrings* of
single-use words (field names and values inside long words) recur across blocks enough to matter
for spelling, which is the compression question and is already what bzip2's own model removes.
