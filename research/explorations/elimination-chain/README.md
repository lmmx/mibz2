# Open Narrow elimination critical-path screen

Copied-kernel micro-screen on all 233 Open blocks of Wikidata x4 (`2,668,970` elimination steps),
extending #3696's `elim-screen` harness to break the loop-carried critical path of
`FlatSliceElim::<Narrow>::eliminate::<false>` + `FlatSlice::put`.

Write-up: `docs/journal/2026-12-19-elimination-chain.md` (on `master`).

## Contents

- `elim-screen/`: standalone harness with arms `A` (verbatim safe), `B` (#3696 unchecked),
  `V1a` (16-bit link loads only), `V1` (16-bit link loads + outlined cold `put_slow`),
  `V2` (V1 + link updates hoisted before `put_fast`),
  `V3` (V1 + register-hoisted `(x, y, aw, bw, wx, wy)` + deferred sentinel/width writes + direct equal-width replacement + link updates before `put_fast`),
  `V4` (V3 + lookahead prefetch of `prev(px, 0)` / `prev(py, 1)` + hoisted next-node loads),
  `V5` (V3 + in-register 16-byte word payload cache),
  `V6` (clean single-callsite register-hoisted V3 with by-value `put_slow_val`).
- `results/screen-default.txt`: 15 interleaved rotated rounds, default release build.
- `results/screen-jcc32.txt`: 15 interleaved rotated rounds, `-C llvm-args=-x86-branches-within-32B-boundaries`.
- `results/spill-audit.txt`: static instruction count, stack frame size, `rsp` references, and call count per arm in both builds.
- `results/llvm-mca-arm-b-type0.txt`, `results/llvm-mca-v6-type0.txt`: `llvm-mca -mcpu=skylake -iterations=100 -bottleneck-analysis` on the compiled Type 0 strict hot loop.

## Reproduce

Generate `/tmp/elim.dump` from `ebe048eaf6` with `research/explorations/instruction-count-ideation/census.patch` (see that directory's README), then:

```sh
(cd research/explorations/elimination-chain/elim-screen &&
 cargo build --release &&
 ./target/release/icr3-elim-screen /tmp/elim.dump 15 A,B,V1a,V1,V2,V3,V4,V5,V6 &&
 CARGO_TARGET_DIR=target-jcc RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --release &&
 ./target-jcc/release/icr3-elim-screen /tmp/elim.dump 15 A,B,V1a,V1,V2,V3,V4,V5,V6)
```
