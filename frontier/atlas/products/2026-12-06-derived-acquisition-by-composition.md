# Acquiring deep derived columns by composition along the context tree

**Kind:** exact band-elimination operation counts with row-for-row exactness on the 116 held-out
Wikidata blocks. Zero timings; no consumer benchmark; no `src/` or catalogue edits.

**Investigation:** `permutation-product-discovery--derived-acquisition-by-composition` (mechanism
`derived-text-composition-acquisition`), campaign lead 4.
**Frozen registration:** [`registration.md`](../../../research/permutation-product-probes/derived-acquisition-by-composition/registration.md)
at `cc82c948` (SHA-256 `ba670ea0…fb569b96`), base `origin/master` `ee1c8875`. Record:
[`INVESTIGATION.md`](../../../research/permutation-product-probes/derived-acquisition-by-composition/INVESTIGATION.md);
code at `5f987dd2` (`src/main.rs` SHA-256 `2d82b3b4…485af0`; engine copied verbatim from
`depth-one-routing-acquisition`); manifest `data/SHA256SUMS`. Corpus `wikidata.bz2` SHA-256
`82f65ace…9915` from `origin/bench-data` `a0692452`; E0 exact (`Σn = 104,398,845`,
`Σr(L) = 7,508,693`); 0 exactness mismatches.

## Question

Composition `D_v∘D_w = D_{η(v)w}` lets a deep context's column be built inside a shallow derived
column instead of from `L`. Along the path `u_1 ⊂ … ⊂ u_8` under each block's widest 8-gram, and
over the trie of its 16 widest 4-grams, is that cheaper than eliminating `L` directly, and is each
level cheaper than the last?

## Result

| | `E_sub` (primary) | `E_hop` |
|---|---:|---:|
| direct `L → u_8` | 15,574,339 (`0.1492 n`) | 50,786,172 (`0.4865 n`) |
| chain `L → u_1 → … → u_8` | 15,290,168 (`0.1465 n`) | 24,548,508 (`0.2351 n`) |
| **chain / direct (D1 `≤ 0.90`)** | **0.9818 — FAIL** | 0.4834 |
| first-level share of the chain | 83.2% | 86.5% |
| levels 2–8 together | 2,562,012 (`0.0245 n`) | 3,307,845 (`0.0317 n`) |
| **tree(16) / direct_sum(16) (D3 `≤ 0.50`)** | **0.7825 — FAIL** | 0.5350 |
| tree(16) / first-letter factoring | 0.9966 | 0.9866 |

D2 (each level `≤ 0.5×` the previous) **FAILS**: per-level costs `12.73M, 2.02M, 0.18M, 121, 30,
0.17M, 0.14M, 0.05M` follow how many rows each refinement drops, not depth.

## Mechanism and disposition

In the dual of `v4d`'s endpoint elimination the work is eliminating the target's complement:
`1.70` steps per `L` run to reach `u_1`, `2.07` to reach `u_8`. That cost is nearly independent of
the target, so composition cannot reduce it; it makes every deeper column after the first cheap
(seven further columns for `0.0245 n`). Acquisition along the context tree reduces to acquiring
the first derived column (`≈ 0.12 n` steps here). **Scoped negative** for lead 4's single-target
and trie amortisation in the registered model; useful as a positive for multi-depth tables: once
one shallow column exists, its subtree is nearly free. The binding obstruction is the composition
note's §3 open item: obtaining the first derived column without eliminating `L`.

**Next question (not taken):** a target-driven union root `A_U` (the first-letter sections the
targets need, `|U| ≈ 12`) eliminated once, then split, against the all-`σ` halving STOP (`1.24 n`).
