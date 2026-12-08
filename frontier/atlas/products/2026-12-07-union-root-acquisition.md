# Acquiring the needed first-letter columns through one union root: PASS on both frozen rules, still 4.27× Open's edges

**Kind:** exact band-elimination operation counts with row-for-row exactness on the 116 held-out
Wikidata blocks. Zero timings; no consumer benchmark; no `src/` or catalogue edits.

**Investigation:** `permutation-product-discovery--union-root-acquisition` (mechanism
`target-union-root-elimination-split`). It answers the next question left open by
[derived-acquisition-by-composition](2026-12-06-derived-acquisition-by-composition.md).
**Frozen registration:** [`registration.md`](../../../research/permutation-product-probes/union-root-acquisition/registration.md)
at `9e2eb9ed`, base `origin/master` `42b7c1b8`. Record:
[`INVESTIGATION.md`](../../../research/permutation-product-probes/union-root-acquisition/INVESTIGATION.md);
probe at `d79d4723` (engine byte-identical to `derived-acquisition-by-composition/src/`); manifest
`data/SHA256SUMS`. Corpus `wikidata.bz2` SHA-256 `82f65ace…9915` from `origin/bench-data`
`a0692452`. Gates: E0 exact; E1 reproduces the earlier `first_letter(16)` exactly
(`191,734,439` `E_sub`, `386,575,556` `E_hop`); E2 0 mismatches.

## Question

The 16 widest 4-gram targets need about 12 first-letter derived columns. Separate eliminations
from `L` repeat the complement elimination 12 times; the all-`σ` halving (STOP, `1.26 n`) pays to
separate all 88 letters. Does eliminating `L` once to the union `A_U` of the needed letters, then
splitting it, amortise?

## Result (`E_sub`)

| arm | steps | `/ n` |
|---|---:|---:|
| `S_U`: 12 separate roots from `L` | 166,724,337 | 1.5970 |
| `E(L → A_U)` (`A_U` = `0.505 n` rows) | 8,669,555 | 0.0830 |
| `F_U`: union root, flat split | 76,856,916 | 0.7362 |
| **`H_U`: union root, row-balanced halving** | **32,830,835** | **0.3145** |
| 16 targets, `H_U` roots + second stage | 57,840,937 | 0.5540 |

- **U1 PASS:** `H_U / S_U = 0.1969` (`≤ 0.50`); every block in `[0.164, 0.232]`.
- **U2 PASS:** the 16 widest 4-gram columns cost `0.554 n` (`≤ 1.00 n`), `0.30×` the earlier
  `tree(16)` and `first_letter(16)` (`1.83 n`).
- `E_hop` is undefined in the copied engine for multi-interval targets and is not reported for the
  union arms (deviation recorded before the full run).

## Mechanism and scope

A root's cost is the cost of eliminating its complement. The complement of half the rows costs
`0.083 n`, less than one single-letter root (`≈ 0.13 n`). After that only the 12 needed letters are
separated (`0.23 n` over five halving levels). So restricting the alphabet to the targets' letters
removes most of the all-`σ` halving cost, and the separate roots were paying the shared complement
twelve times.

This is a structural count, not a constructor or a saving. Against lead 0r's baseline (Open's
`13.53M` edges on these blocks), `57.84M` steps for the 16 columns are `4.27×` Open, displace no
Open edge by themselves, and leave interval discovery and spelling uncharged. Steps are not time.
Useful where several derived columns are wanted at once: the first derived column's cost, the
obstruction named by the previous take, is shared across all targets by one union root.
