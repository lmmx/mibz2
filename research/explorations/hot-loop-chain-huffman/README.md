# Huffman decode critical-path screen

Copied-kernel screen of `Huff::decode_run` (`src/huff.rs` at `a3dff72abe`) on every block of
Wikidata x4 (431 blocks) and `ab gen`'s text corpus (52 blocks), after the method of
`docs/journal/2026-12-19-elimination-chain.md`. Write-up:
`docs/journal/2026-12-19-hot-loop-chain-huffman.md`. Result: zero keepers.

## Contents

- `capture.patch`: throwaway patch on `a3dff72abe` (env `HLC_DUMP`) recording every
  `decode_runs` call's runs, used tables, reader state and input bytes, plus
  `examples/hlc_capture.rs` (a single-threaded `mibz2::decode`).
- `huff-screen/`: the harness. `src/a/` holds the verbatim `huff.rs` and `bits.rs` (fields and
  private helpers made `pub(crate)`, plus a harness-only `Huff::from_dump`);
  `src/main.rs` the verbatim `decode_runs_inner` driver under the BMI2 wrapper, the exactness
  check and the paired timing; `src/variants/` arms V1–V9 (`base.rs.tpl` is the verbatim
  `decode_run` as a free function, from which V1–V6 were generated).
- `results/CONTRACT.md`: the frozen comparison and keep/kill rule (with the V7–V9 addendum).
- `results/screen-{default,jcc32}.txt` (A, V1–V6) and `results/screen-{default,jcc32}-v7-v9.txt`:
  15-round paired medians, both builds.
- `results/mca-<arm>-noalias{true,false}.txt` and `results/asm-default/hot-<arm>.s`:
  `llvm-mca -mcpu=skylake -iterations=100 -bottleneck-analysis` on each arm's hot batch (the
  instructions Callgrind counts at 90% or more of the hottest; not meaningful for V9).
- `results/dynamic-audit-wikidata.tsv`: Callgrind instructions, stack references and stack stores
  per symbol, and the hot batch's stack references, per arm.
- `results/static-audit-{default,jcc32}.tsv`: instructions, frame, `rsp` references and calls of
  the function holding each arm's inlined kernel.
- `results/path-shares-wikidata.txt`: lookups per path for A.
- `results/perblock-wikidata-<arm>.tsv`, `results/cost-model-wikidata.txt`: per-block minimum
  times and the symbols-plus-runs fit.
- `cgparse.py`, `static_audit.py`: the Callgrind and objdump parsers.

## Reproduce

```sh
# corpora
git fetch origin bench-data && git archive origin/bench-data windows/wikidata-20261019 | tar -x -C /tmp/w
cargo build --release --examples
python3 bench/wikidata.py build bench/wikidata.json /tmp/w/windows/wikidata-20261019 target/release/examples/windows corpora/wikidata.bz2  # needs lbzip2
target/release/examples/ab gen /tmp/gen 16
# capture
git worktree add --detach /tmp/wt a3dff72abe && git -C /tmp/wt apply $PWD/research/explorations/hot-loop-chain-huffman/capture.patch
(cd /tmp/wt && cargo build --release --example hlc_capture &&
 HLC_DUMP=/tmp/hlc/wikidata.dump target/release/examples/hlc_capture $OLDPWD/corpora/wikidata.bz2 &&
 HLC_DUMP=/tmp/hlc/text.dump target/release/examples/hlc_capture /tmp/gen/text.bz2)
# screen, both builds
cd research/explorations/hot-loop-chain-huffman/huff-screen
cargo build --release && ./target/release/hlc-huff-screen 15 A,V1,V2,V3,V4,V5,V6,V7,V8,V9 /tmp/hlc/wikidata.dump /tmp/hlc/text.dump
CARGO_TARGET_DIR=target-jcc RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --release
./target-jcc/release/hlc-huff-screen 15 A,V1,V2,V3,V4,V5,V6,V7,V8,V9 /tmp/hlc/wikidata.dump /tmp/hlc/text.dump
# per-block cost model
HLC_PERBLOCK=A ./target/release/hlc-huff-screen 1 A /tmp/hlc/wikidata.dump > perblock.tsv
```

With 0 rounds the harness runs the exactness pass and one warm-up round and prints no table
(the profiling setting the audits use: two passes of each arm, three of A when it is the only arm).
