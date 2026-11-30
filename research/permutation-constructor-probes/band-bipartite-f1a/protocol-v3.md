# Frozen protocol addendum: `v3` census-recorded interval replay

**Claim:** `permutation-constructor-golf` (one bounded constructor-cost lever on the existing `f1a` online baseline).
**Status:** written and committed before any `v3` timing (RULES C1a). The original [`protocol.md`](protocol.md) still governs everything not restated here; its STOPs and guard failure stay as recorded.

## What changes, and only this

In `v2`, the three-way merge of thin runs × `bands` (incoming word) × `bands_by_dst` (outgoing word) runs twice: once in the census, then again in the elimination pass inside `rank+elim`, interval for interval (about 62k intervals a block, 1.9 rows each). The receipt names this merge as the root cost.

`v3` runs the merge once. The census writes each intersection interval into a sequential record buffer (8 bytes: `zp0: u32` = the interval's start in `Q`, `key: u16`, `span: u8` (a thin run is at most 255 rows), `kind: u8`). `kind` says literal digram (key = dense pair index), short-word digram (the pair goes in a side vector, read in order), or not a candidate. The elimination pass replays the buffer in order, reconstructing `j` by summing spans, and does nothing else differently: same cut, same fused codes, same `elim_v`/`elim_code`, same `kept_bits`, same wiring, same consumer. Output must be byte-identical to `v2` arm for arm; the product (visits, edges, dictionary) must be identical too.

Also added, measurement only: `rank+elim` is split into `qdec` (the `outq -> q_ranks` decode) and the rest, for both `v2` and `v3`.

## Arms

`v3_B2_compact`, `v3_B4_lit_only` (and their 4-lane variants), each beside its matched `v2` arm and the two controls, in one interleaved suite. No other parameter changes; `min_cut_frac = 0.15` as frozen in the receipt.

## Exactness before timing

The existing `exact` command, extended with the `v3` arms: exhaustive n = 1..=6, synthetic/multicycle, guards and all 233 admitted plus 198 forced non-admitted Wikidata blocks; and the product metrics (`vis_M`, `edg_KiB`, `rep_KiB`, `1use`, fused codes) must equal `v2`'s.

## Machine and cells

This cloud container (4 vCPU Intel Xeon @ 2.10 GHz, not the receipt's Haswell VM), one thread pinned with `taskset`, baseline x86-64 build. Absolute times are not comparable with the receipt's; the comparison is the matched in-harness `v2` arm. Held-out `wikidata[117..233]`, 7 interleaved repeats, WARM and COLD as the harness already does. Train (`wikidata[0..117]`) was used once, before this file, only to read `v2`'s phase breakdown on this machine.

## Decision rule

- **Falsifier (smallest):** if `v3`'s held-out COLD median `rank+elim` is not at least 20 ms below its matched `v2` arm's for both `B2` and `B4`, the lever is refuted for this product.
- **New constructor record:** `v3_B4_lit_only` (or `v3_B2_compact`) is a new best online `f1a` constructor record if its held-out COLD median `C` is below the matched `v2` arm's and the two `C` `min..max` ranges do not overlap. Otherwise: no gain, recorded as such.
- Memory: report the record buffer in peak scratch. A record that raises peak scratch is still reported, with the rise.
- No decoder claim. H1/H2 against the controls are reported as before; the expectation is that they still fail (the receipt's gap is +346 ms, this lever addresses at most the second merge).
- Marginal-value stop: one attempt. No retuning after held-out data, no repeat to obtain a pass.
