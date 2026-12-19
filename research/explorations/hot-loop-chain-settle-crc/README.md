# Settle plus CRC: critical-path screen

This is a copied-kernel screen of Open's page settlement:
`PageSettlement::<true>::settle` in `src/open/out_tail_tour.rs`, with its fused AVX2 RLE1-quartet
test and PCLMULQDQ CRC-32 fold, and the `find_runs`, expansion and `update_with` fallback. It
replays every `settle` call the shipped decoder makes on the 233 Open blocks of Wikidata x4.
Claim `hot-loop-chain-settle-crc`; the method is `docs/journal/2026-12-19-elimination-chain.md`.

The write-up is `docs/journal/2026-12-19-hot-loop-chain-settle-crc.md`. The contract and the
keep/kill rule were frozen before timing, in `RULE.md`.

## Contents

- `capture.patch`: a throwaway patch on `a3dff72abe`. It dumps each `settle` call's state and
  `out[at..d]` when `SETTLE_DUMP` is set, and adds `examples/settle_capture.rs`, which calls
  `decode_parallel(.., 4)`. The sequential `decode` never reaches the tour, because its compact
  route ends in `finish`.
- `settle-screen/`: the harness.
  - `verbatim.rs` holds arm A's kernels, copied verbatim.
  - `variants.rs` holds the variant kernels.
  - `main.rs` holds the verbatim `settle` body, generic over its kernels, and the replay,
    exactness check and timing.
- `audit.py`: per-function instructions, stack frame, `rsp` references and calls. It extracts
  the hot loop and runs `llvm-mca` on it at `-mcpu=skylake` (`-noalias=true` and `false`) and
  at `-mcpu=sapphirerapids`.
- `results/`:
  - `screen-default.txt`, `screen-jcc32.txt`: 15 rounds, interleaved and rotated.
  - `crc-text-x4-*.txt`: the text_x4 CRC kernels over 64 KiB tiles.
  - `spill-audit-*.tsv`, `mca-*/`: the compiled-loop audit, with raw `llvm-mca` output and
    the loop listings.
  - `explore-3round.txt`: the exploratory pass made before `RULE.md` was frozen. It is not
    evidence.

## Arms

| arm | change |
|---|---|
| A | verbatim `settle` and kernels |
| V0 | A's kernels through the parameterised copy (control) |
| V1 | byte reversal by one 256-bit `vpshufb` per 32 B instead of one 128-bit `pshufb` per lane |
| V2 | lanes reduced by carry-less multiplication (x^384, x^256 and x^128 folds in parallel); the remainder folded 16 B at a time; one 16-byte table step. A uses a 64-byte table pass plus up to 64 remainder bytes by table |
| V3 | V1 + V2 |
| V4 | V3 + prefix reuse: on a quartet hit at 64-byte block b ≥ 1, the lanes hold the CRC of bytes [0, 64b), which expansion never moves, so the fallback CRCs only the rest |
| V5 | VPCLMULQDQ on two ymm accumulators + V2's finish + prefix reuse. Detected at run time; Comet Lake lacks it |
| V6 | V2 + prefix reuse, with 128-bit reversal |

## Reproduce

```sh
git worktree add /tmp/cap a3dff72abe && (cd /tmp/cap && git apply <this dir>/capture.patch &&
  cargo build --release --example settle_capture &&
  SETTLE_DUMP=/tmp/wd.settle target/release/examples/settle_capture corpora/wikidata.bz2 4)
cd settle-screen && cargo build --release &&
  ./target/release/settle-screen stats /tmp/wd.settle &&
  ./target/release/settle-screen screen /tmp/wd.settle 15 A,V0,V1,V2,V3,V4,V5,V6 &&
  ./target/release/settle-screen crc /tmp/text_x4.raw 15      # bzip2 -dc text.bz2 > /tmp/text_x4.raw
CARGO_TARGET_DIR=target-jcc RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --release
python3 ../audit.py target/release/settle-screen ../results/mca-default settle_screen::
```

`corpora/wikidata.bz2` is built by `bench/corpus.sh`. If `lbzip2` is missing, its window
oracle can be given a `bzip2 -dc` shim, and the corpus's SHA-256 is still checked.
`text.bz2` comes from `ab gen DIR 4`. The capture runs on four threads, so its records come
out in a different order on each run. Totals are stable: 22,406 calls and 209,786,291 bytes.
The capture used for these results hashes to SHA-256 `abbae932…311884b`.
