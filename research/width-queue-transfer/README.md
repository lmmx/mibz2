# Resolve epochs and width classes while sealing

The question for `width-queue-transfer` is whether a faster edge writer
pays for its producer over an entire 10-thread Wikidata ×4 decode on
the i9-10900K. The comparison belongs to
`decoder-composition--carried-facts`. This registration changes no
production feature, queue row or default.

## What is fixed

* Both arms include parallel scan, the worker stack and the split queue.
  The control is [#3780](https://github.com/lmmx/mibz2/pull/3780),
  `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de`, using
  `par-fused,worker-kernel-stack,split-flatq`.
* The [candidate](https://github.com/lmmx/mibz2/compare/6efb039ecb2ed8d5ecc57b51a078aac3f16a36de...31914c851b187893b5a5c183fd20013fd87c66d1)
  adds `width-queue` at `31914c851b187893b5a5c183fd20013fd87c66d1`.
  It replaces bands with complete wire instructions at seal. The same
  source ranks, word codes, destinations and packed edges reach the tour.
  The [safety record](checks/README.md) covers late refusal and scratch
  reuse. Both experimental pins remain separate from master.
* Use locked Rust 1.99.1 (58cf8f9c3) release and the same
  [decoder clock](../retained-rank-transfer/clock.rs) in all four
  executables. Default has empty RUSTFLAGS. JCC32 uses
  `-C llvm-args=-x86-branches-within-32B-boundaries`.
  [child.sh](child.sh) builds archives of the exact role commits,
  checking the compiler and executable checksum on validation. Fetch
  the two role commits before going offline.

## Forecast and decision

The [24-candidate ranking](https://github.com/lmmx/mibz2/blob/4e26cfdd05689be9906d0f6d294d4fdda47e9702/docs/journal/2026-12-20-astra-codesign.md)
put W1 first. Its initial 0.805% estimate missed the 1% paper gate.
A separately frozen diagnostic showed that charging the seal and the
wire together still left local paired savings of 10.59% and 18.07%.
The [held-out workers](https://github.com/lmmx/mibz2/blob/7a5a3e8e61c335c6d64d3b14e93b33e294c5fa12/docs/journal/2026-12-20-astra-codesign.md)
saved 3.23% and 0.56% across the last 116 Open blocks. Both orders
agreed, with only eight aligned wins in fifteen pairs.

[Freeze](https://github.com/lmmx/mibz2/blob/ccde956873cd35ac7b220376bbdfebebb3b901b1/research/composition-probes/carried-facts/results/W1-forecast.json)
at the control measured in #3786. Apply the Rust 1.99.1 combined
kernel ratios only to the 17.369 / 17.461 core-ms covered on one
copy. Convert the difference with the planner's 0.416 ×4 wall factor.
No direct worker extrapolation or credit for retained ranks.

| Layout | Measured control ms | Kernel ratio | Forecast ms | Forecast ratio | GB/s |
|---|---:|---:|---:|---:|---:|
| Default | 98.6141 | 0.894068 | 97.8487 | 0.992238 | 8.572 |
| JCC32 | 99.2949 | 0.819262 | 97.9821 | 0.986778 | 8.561 |

The [plan](../../bench/cooperative/bench-width-queue-i9.json) gives two
batches of eight scored rounds each. Discard a warm-up round per batch,
rotate and reverse arm order globally, keep the same placement and
verify the regime. Limit each batch to 850 seconds and the investigation
to 1,200 cumulative workstation seconds. Only the matching complete
grid can establish a result. Reject any contract failure.
[Score](score.py) within each round and layout. **KEEP for integration
study** only if median paired wall is ≤0.99 default and <1.00 JCC32.
Otherwise **STOP**. Report wins, arm medians, sum ratios, CPU, peak RSS
and forecast misses. This test does not decide adoption.

Each child repeats the identical level-9 stream in memory, warms the
decoder and measures one full decode through the last callback and
return. Verify block and stream CRCs, 838,800,784 delivered bytes and
1,724 blocks, no parallel fallback and the sum of chunk endpoints.
A further untimed decode checks the endpoints and a fixed digest of
all bytes against the [system reference](../retained-rank-transfer/reference.rs).
Measure CPU as process user and system ticks across threads. RSS is
process high-water through the timed decode, including setup and warm-up.
See the separate direct byte comparisons below.

## Reproduce from the registration checkout

Use the repository fixtures including `corpora/wikidata.bz2`, the
pinned toolchain, libbz2, and a host supporting the split path. The
ignored test reads the four copies from the candidate archive.

```sh
P=research/width-queue-transfer
R=research/retained-rank-transfer
B=6efb039ecb2ed8d5ecc57b51a078aac3f16a36de
C=31914c851b187893b5a5c183fd20013fd87c66d1
D=$(mktemp -d)
mkdir "$D/base" "$D/candidate"
git archive "$B" Cargo.toml Cargo.lock README.md rust-toolchain.toml src examples benches tests | tar -x -C "$D/base"
git archive "$C" Cargo.toml Cargo.lock README.md rust-toolchain.toml src examples benches tests | tar -x -C "$D/candidate"
bash "$P/checks/build.sh" "$D/base" "$D/candidate" "$D/bin"
python3 -B "$R/checks/check.py" "$D/bin"
bash "$R/checks/blocks.sh" "$D/bin"
python3 -B "$P/checks/mutate.py" "$D/candidate"
mkdir -p "$D/candidate/corpora"
for i in 1 2 3 4; do cat corpora/wikidata.bz2; done > "$D/candidate/corpora/wikidata-x4.bz2"
(cd "$D/candidate" && cargo test --lib --locked --features par-fused,worker-kernel-stack,width-queue width_wikidata_and_reject_after_seal -- --ignored)
(cd "$D/candidate" && MIBZ2_X4_CORPUS=corpora/wikidata-x4.bz2 MIBZ2_X4_EXPECT_PROGRAMS=932 cargo test --lib --locked --features par-fused,worker-kernel-stack,width-queue wikidata_x4_programs_accepted -- --ignored)
rustc --edition=2021 -O "$R/reference.rs" -o "$D/reference"
bzip2 -dc corpora/wikidata.bz2 | "$D/reference"
just validate-bench-width-queue-i9
```

The dry run validates both eight-round ranges through the compiled
harness without decoding. For the final evidence, verify with
`python3 -B bench/cooperative.py --verify-bundle BUNDLE` and run
`python3 -B research/width-queue-transfer/score.py EXTRACTED_DIRECTORY READY_SHA`
on the matching checkout.
