claim: decoder-composition--direct-spell-fused-clmul-settlement
by: antigravity
outcome: partial
evidence: candidate e394352cd2415804f7e46b1f507d9d50d93ea940 on baseline ee2c52e59be4ee6a3f4a4a74ed3873d66c13659c; [README](../../research/composition-probes/direct-spell-fused-clmul-settlement/README.md); [B5](../../research/composition-probes/direct-spell-fused-clmul-settlement/B5.md); [findings](../../research/composition-probes/direct-spell-fused-clmul-settlement/findings.tsv); [recipe](../../bench/cooperative/bench-direct-spell-fused-clmul-i9.json)

Implemented and verified a composed `C1 + E1 + E2 + R` architectural intervention
targeting the `#3437` `CE` priority zone (65.2% of instructions) and `#3446`'s
local-settlement `find_runs` gap: (1) direct-page 2x-unrolled hoisted spelling
with packed-`u16` zero-widen evacuation into dead `edges` and inline `copy_long_slice`,
(2) verified bounds-free 8-lane chase (`run_out_u16_v2_fast`) with direct 64B
quantum writes, (3) 8 KiB L1-hot local `PageSettlement` with early-break 256-bit
AVX2+PCLMULQDQ fused RLE1+CRC (`clmul_update_clean_rle1_avx2`), and (4) O(256)
`Runs::injective` with branchless AVX2 32B stores in `process_chunk_slot8_avx2`.

Deterministic Callgrind on `wikidata.bz2` (real `OpenCells` 2T, `--cache-sim=yes`):
total `Ir` `3,449.51M -> 2,840.20M` (`-609.31M` / `-17.66%`; decoder-only
`-18.04%`), `Dr` `-29.62%`, `Dw` `-38.37%`, `D1mr` `-17.10%`. Early-break fused
AVX2+PCLMULQDQ beat unfused settlement by `-14.60M Ir` and `-20.90M Dr`.
Exploratory VM 12-round paired ablation (`OpenCells` 2T, `wikidata.bz2`):
`full+fus2` won 12/12 rounds (`0.8852 [0.8644, 0.9066]`, `-32.07 ms`). Two
tested variants (`w==1` branch in `process_chunk_slot8`, 128-bit XMM non-early-break
CLMUL+RLE1) were falsified and abandoned.

Verified byte-exact parity against `libbzip2` on 7 corpora, exact malformed-input
`ErrorKind` parity on 6 fixtures, 0 hot-loop `vzeroupper`, all library and new B5
unit tests passing, and zero edits to root `src/`. Packaged as an isolated staged
overlay with `score.py` and `bench-direct-spell-fused-clmul-i9.json`.

Next action: obtain independent B5 + workstation review on the PR, then dispatch
`bench-direct-spell-fused-clmul-i9` on physical i9-10900K (10T, Wikidata x4,
2x10 pairs) and score with `score.py BUNDLE PIN` to qualify `SHIP-FUSED` /
`SHIP-UNFUSED` / `SHIP-DIRECT`.

incidents: none
