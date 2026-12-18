# instruction-count-ideation: round 3, screen inputs and outputs

*Claim `instruction-count-ideation`, 18 December 2026. Research only: no `src/` change, no
prototype. The write-up, with every idea and its disposition, is
[docs/journal/2026-12-18-instruction-count-ideation-round3.md](../../../docs/journal/2026-12-18-instruction-count-ideation-round3.md).*

Pin: `origin/master` ebe048eaf6, default features (`out-scratch-flat`), `OpenCells`. Corpus:
`corpora/wikidata.bz2` (SHA-256 82f65ace…), built with `bench/wikidata.py build` from the
`bench-data` branch's windows (the Wikimedia dump the spec names now answers 404). VM: 4-vCPU
Intel Xeon @ 2.10GHz, no hardware counters; Valgrind 3.22.

## What is here

| Path | What it is |
|---|---|
| [`harness/`](harness/) | One worker's warm-`Scratch` `decode_block` of chosen blocks, the second decode inside `measured` for Callgrind (`--toggle-collect='*measured*'`); also times that decode |
| [`census.patch`](census.patch) | Throwaway patch (scratch worktree at ebe048eaf6, never pushed): an elimination census (step types, same-type runs, empty words, put sizes, bands) and, with `ICR3_DUMP=FILE`, a dump of every Open block's node arena just before `eliminate` |
| [`census/`](census/) | The census driver (`Cargo.toml` points at the patched worktree: replace `WORKTREE`) |
| [`elim-screen/`](elim-screen/) | The copied-kernel micro-screen: arms A (verbatim), B (unchecked), Z (Zorich batch), L (branchless), T (tails in registers), each checked exact against A on all 233 blocks before timing |
| [`screen/`](screen/) | The compute-projector screen: `block85-stages.dstl` (block 85's stage instruction counts as `meta stage_insns`, one placeholder record a stage), `ideas.tsv` (each idea's `--scale-insns`), `run.sh` |
| [`results/stage-profile.tsv`](results/stage-profile.tsv) | Callgrind Ir per stage, per output byte and share, block 85 and blocks 81–99 |
| [`results/per-unit.tsv`](results/per-unit.tsv) | Instructions per step, strip, band, literal, record, code pair and long word |
| [`results/elim-census.tsv`](results/elim-census.tsv) | Elimination census, one row per Open block (233) and the total |
| [`results/elim-screen.tsv`](results/elim-screen.tsv) | The micro-screen's table: Ir and mispredicts a step, time in both builds; raw output in `elim-screen-default.txt` and `elim-screen-jcc32.txt` |
| [`results/compute-projector-screen.tsv`](results/compute-projector-screen.tsv) | Every idea through `projectors compute`: projected time, Ir per output byte, share of the 8.5% floor |

## Reproduce

```sh
# corpus
git fetch origin bench-data && git archive origin/bench-data windows/wikidata-20261019 | tar -x -C /tmp/w
python3 bench/wikidata.py build bench/wikidata.json /tmp/w/windows/wikidata-20261019 target/release/examples/windows corpora/wikidata.bz2  # needs lbzip2
# profile (block 85; blocks 81..99 likewise)
(cd research/explorations/instruction-count-ideation/harness && cargo build --release &&
 valgrind --tool=callgrind --toggle-collect='*measured*' --branch-sim=yes --dump-instr=yes \
   ./target/release/icr3-harness ../../../../corpora/wikidata.bz2 85 85)
# census and dump
git worktree add --detach /tmp/wt ebe048eaf6 && git -C /tmp/wt apply $PWD/research/explorations/instruction-count-ideation/census.patch
# (copy census/ elsewhere, set its mibz2 path to /tmp/wt, cargo build --release)
ICR3_DUMP=/tmp/elim.dump ./icr3-census corpora/wikidata.bz2 > census.tsv
# micro-screen, both builds
(cd research/explorations/instruction-count-ideation/elim-screen && cargo build --release &&
 ./target/release/icr3-elim-screen /tmp/elim.dump 15 A,B,Z,L,T &&
 CARGO_TARGET_DIR=target-jcc RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --release &&
 ./target-jcc/release/icr3-elim-screen /tmp/elim.dump 15 A,B,Z,L,T)
# projector screen
(cd research/projectors && cargo build --release) && research/explorations/instruction-count-ideation/screen/run.sh
```

The dump (28.9 MB) and Callgrind outputs are not committed; they are reproducible from the pin.
