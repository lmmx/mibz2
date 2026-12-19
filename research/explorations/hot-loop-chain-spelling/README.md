# hot-loop-chain-spelling

Critical-path micro-screen of Open's spelling hot loops (`Program::spell` in
`src/open/out_tail_tour/program.rs` and `spell_direct_no_settle` + `spell_codes_until_long` +
`evacuate_to_edges_u16` in `src/open/out_tail_tour.rs`) on all 233 Open Wikidata blocks.

Full analysis, `llvm-mca` tables, spill audit, paired-median results, whole-decode estimate, and
i9 confirmation protocol: [docs/journal/2026-12-19-hot-loop-chain-spelling.md](../../../docs/journal/2026-12-19-hot-loop-chain-spelling.md).

## Contents

- `spell-screen/`: standalone Cargo crate with verbatim baselines (`P0`, `T0`), 13 variants
  (`P1`–`P7`, `T1`–`T6`), byte-exactness verification across all 233 Open Wikidata blocks, and
  15-round interleaved rotated paired-median timing.
- `results/timing_default.txt`: raw 15-round paired-median output (default release build).
- `results/timing_32b.txt`: raw 15-round paired-median output (`-C llvm-args=-x86-branches-within-32B-boundaries`).
- `results/spill_audit.tsv`: per-arm instruction, stack-frame, `rsp`-reference, and call counts in
  both builds.
- `results/mca/*.txt`: raw `llvm-mca -mcpu=skylake -iterations=100 -bottleneck-analysis` outputs
  (`-noalias=true` and `-noalias=false`) for baseline (`P0`, `T0`) and winning (`T5`/`P6`) hot loops.

## Summary of keepers

- **P6** (`Program::spell` -> 2x in-loop `LONG` + inline AVX2 32B/64B `LONG` copy): `0.8139x`
  default (`-18.6%`), `0.8570x` 32B-aligned (`-14.3%`), 15/15 rounds, `120 B -> 56 B` frame.
- **P7** (portable SSE2 fallback): `0.8313x` default (`-16.9%`), `0.8776x` 32B-aligned (`-12.2%`).
- **T5** (`out_tail_tour` -> outlined single-`LONG` 2x + inline AVX2 32B/64B `LONG` copy):
  `0.8550x` default (`-14.5%`), `0.8831x` 32B-aligned (`-11.7%`), 15/15 rounds,
  `152 B -> 56 B` frame, `128 -> 24` `rsp` refs.
