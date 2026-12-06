# Investigation record: `derived-acquisition-by-composition`

- **Investigation:** `permutation-product-discovery--derived-acquisition-by-composition`
- **Mechanism:** `derived-text-composition-acquisition`
- **Campaign lead:** 4 (acquisition by composition) in
  [derived-bwt-campaign-opportunities](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md).
- **Frozen registration:** [`registration.md`](registration.md), commit `cc82c948332253f123fc04f65aa85fc77f83b841`
  (SHA-256 `ba670ea078503f374307b3290b4659db79401010066586aba194ae5afb569b96`), base `origin/master`
  `ee1c887537`, pushed before any code or data.
- **Kind:** exact band-elimination operation counts with row-for-row exactness checks on the 116
  held-out Wikidata blocks. Zero timings; no `src/`, catalogue, queue or spending changes.

## Attempt 1 — the frozen census

**Code.** `src/engine.rs` is the band-elimination engine (`eliminate_sub`, `eliminate_hop`,
`compact_bands`, `verify_bands_exact`, `load_admitted`) and `src/open_core.rs` the Open admission
core, both copied verbatim from `depth-one-routing-acquisition` (only visibility widened).
`src/main.rs` builds per block: `LF`, the text by the `FL` cycle walk, suffix order and a cyclic
Kasai LCP (to name context intervals, uncharged as registered), the path `u_1 ⊂ … ⊂ u_8` under the
widest 8-gram, and the 16 widest 4-grams with their prefix trie. Every product partition is checked
row for row against a brute-force first return of `LF` (`verify_bands_exact`), in both metrics.
`derived r_D` is computed independently from backward return words compared byte for byte.

**Corpus.** `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452` with
`bench/wikidata.py build` (431 blocks, 0 windows failed; libbzip2 and lbzip2 checks), SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (matches the spec). Admitted
233, held out the last 116.

**Deviation recorded before reading the totals.** The registration lists "peak live bands per arm"
as a memory proxy. The copied engine does not expose live-band peaks and I did not modify it;
the record reports the band count of every intermediate product (`bands_d`, and merged unlabelled
`merged_d`) instead. No decision rule uses this quantity.

**Process note.** A first full run was started from a build whose `main.rs` failed `clippy`
(`contains_key` then `insert`). The fix (`entry` API) changes no behaviour; the census below was
rerun from the committed source so the data are pinned to it.
