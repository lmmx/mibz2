# Registration: cross-block reuse of derived-column return words

Frozen on 7 December 2026 on `origin/master` `42b7c1b8`, before any census code ran on data.
Investigation `permutation-product-discovery--cross-block-return-word-reuse`, mechanism
`cross-block-return-word-dictionary`. Exact counts only: no timings, no `src/` changes, no
catalogue row, no workstation queue or spending change.

## Premises (not re-proved)

- Derived-column routing ([receipt](../../../frontier/atlas/products/2026-12-06-derived-column-routing.md)):
  on the 116 held-out Wikidata blocks the `top_3gram` derived column has `|V| = 422,682` distinct
  return words, and the shared word dictionary (`25.50 MB`) dominates the footprint.
- Long-chain certificate ([receipt](../../../frontier/atlas/products/2026-12-06-long-chain-global-certificate.md)):
  spelling the words costs `0.128 n` even suffix-shared; it is the remaining term.
- Earlier cross-block evidence concerns other objects: the 15 November Rauzy-window census
  ([cross-block](../../../docs/journal/monodromy/2026-11-15-cross-block.md)) found the previous
  block no better than one half the file away; Zeta (22 November) found `0 / 21,862` exact `LF`
  shift matches across consecutive blocks. Neither measured the return-word dictionary.

## Distinct question

A block's derived column at its widest 3-gram `w` emits the text between consecutive occurrences
of `w`. Wikidata is a stream of similar JSON records, so the words between frequent separators
may recur from block to block even though row coordinates do not. Does the previous block,
**re-segmented at the current block's `w`**, already contain a material share of the current
block's word dictionary, beyond a far-block control? If so, a decoder could carry a cross-block
word store and reduce both the dictionary bytes and the spelling term; if not, this escape for
the dictionary is closed in this model.

## Definitions (frozen)

- Blocks: every block of `wikidata.bz2` (rebuilt from `origin/bench-data` `a0692452`, SHA-256
  `82f65ace…9915`) in file order, `0..N`. The BWT input text `T_i` of block `i` (after RLE1, as
  the decoder's columns see it) is reconstructed from `L` and `LF` as a cyclic word.
- Targets: the 116 held-out admitted blocks (the last 116 of the Open-admitted blocks, the same
  split and admission code as `derived-acquisition-by-composition`). E0: `Σn = 104,398,845`.
- `w_i`: the cyclic 3-gram of `T_i` with the most occurrences, ties by smallest bytes (equal to
  the widest 3-gram row interval, ties by smallest `lo`).
- Words of a text `T` at `w`: the cyclic segments `T[q .. p)` between consecutive occurrence
  starts `q < p` of `w` (one per occurrence). `V(T, w)` is the set of distinct words; `U_1` the
  words that occur once.
- Continuity (gate E): summed over the 116 targets, occurrences must equal `2,832,044` (the
  routing receipt's `k_anchor`) and `Σ |V(T_i, w_i)|` must equal `422,682`. Any mismatch halts
  metrics and is reported.
- References for target `i`: **prev** = block `i − 1` in file order (any block, admitted or not;
  the decoder has decoded it already); **prev4** = the union of blocks `i − 4 .. i − 1`;
  **control** = block `(i + ⌊N/2⌋) mod N`. Each reference text is re-segmented at `w_i`.
- Metrics per target and reference `R`, summed over targets before dividing:
  - `cov_bytes` = `Σ_{v ∈ V_i ∩ V(R)} |v| / Σ_{v ∈ V_i} |v|` (distinct dictionary bytes found);
  - `cov_occ` = share of target occurrences whose word is in `V(R)`;
  - `cov_u1` = share of `U_1` bytes of the target found in `V(R)`;
  - also the number of distinct words and the per-block median of `cov_bytes`.

## Decision rule (frozen, primary metric `cov_bytes`, reference prev)

**MATERIAL** iff summed `cov_bytes(prev) ≥ 0.25` **and** `cov_bytes(prev) − cov_bytes(control)
≥ 0.10`. Otherwise **STOP** (scoped): the previous block does not supply a material share of the
dictionary beyond what an unrelated block supplies. `prev4`, `cov_occ` and `cov_u1` are reported
alongside and are not verdicts. If MATERIAL, the receipt states an upper bound on dictionary bytes
saved and leaves pricing (store, lookup, spelling) to a later registered take.

## Budget and deliverables

90 active minutes in this container. A `#![forbid(unsafe_code)]` probe crate here (public `mibz2`
API only; engine and Open admission copied verbatim from `derived-acquisition-by-composition`),
per-block TSV with `data/SHA256SUMS`, an append-only `INVESTIGATION.md`, an Atlas product receipt
and a delta.
