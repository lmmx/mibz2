# Φ-copy naming of derived-column run heads: the literals are exactly the L-runs

**Kind:** structural identity + exhaustive check + held-out census. Counts only; nothing timed; no
catalogue row.
**Investigation:** `permutation-product-discovery--phi-copy-spelling` (mechanism
`phi-phrase-piece-spelling`). **Frozen registration:**
[`registration.md`](../../../research/permutation-product-probes/phi-copy-spelling/registration.md)
at `50c575f5`. Record: [`INVESTIGATION.md`](../../../research/permutation-product-probes/phi-copy-spelling/INVESTIGATION.md);
manifest `data/SHA256SUMS`. Corpus `wikidata.bz2` SHA-256 `82f65ace…9915`, held-out = last 116 of
233 admitted blocks (`104,398,845` B); parity `Σ r_D = 741,399`, `C_word = 34,522,200` reproduced.

## Result

Takes the open part of [`2026-12-06-long-chain-global-certificate.md`](2026-12-06-long-chain-global-certificate.md):
can derived letters be read from Φ-phrase copies instead of walked?

> Reading each `L_D` run head's return word backwards along `LF`, copying from the SA-predecessor
> row while the `L` letters agree, the positions that must be supplied as literals are exactly the
> `L`-run starts on the cycles meeting `I` (`r` for a primitive block). Non-head readings contain
> none.

Proof in the record (adjacency survives an `LF` step iff the letters agree); exhaustive on all
18,025 columns over `{a,b}` `n ≤ 12` and `{a,b,c}` `n ≤ 8`, 0 failures; `N_pred = r` on 116/116
held-out blocks.

| held-out | `/ n` |
|---|---:|
| `N_pred` (Φ literals) = `r` | 0.0719 |
| `N_best` (two-sided pieces) | 0.0723 |
| shared suffix-trie spelling (cited) | 0.1282 |
| frozen rule: `walk + X` | **0.0990 < 0.130: ROOM (lower bound only)** |
| with the certificate paid (`0.121 + walk + X`) | 0.220 |

The literals are the run records the production scanner already emits from the RLE2 stream
(`runs::front`), so the spelling term of chain-seeded acquisition falls to work already paid
upstream. The whole remaining gap sits on one term: `Φ` at the run starts (the certificate,
0.121 `n`). Uncharged: resolution of copied letters, derived-letter ranking, move-structure build,
toehold. Next distinct question: a source for the run-start SA samples cheaper than 1.68 `r` `LF`
steps, against 0.031 `n` of room.
