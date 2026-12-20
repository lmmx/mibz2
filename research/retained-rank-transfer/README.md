# Direct retained-rank construction on the split worker

Claim `retained-rank-transfer`. Comparative development for
`decoder-composition--rank-gap-streams`. This comparison changes no defaults.
It asks whether replacing the two intermediate strip passes by construction
in retained coordinates reduces the wall time of a complete decode.

## Source and prediction

* The control is [#3780](https://github.com/lmmx/mibz2/pull/3780) at
  `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de`. Its feature set is
  `par-fused,worker-kernel-stack,split-flatq`.
* The [experimental patch](https://github.com/lmmx/mibz2/compare/6efb039ecb2ed8d5ecc57b51a078aac3f16a36de...b607368cb83d9449b9428da01ed86b6e6b2c4481)
  at `b607368cb83d9449b9428da01ed86b6e6b2c4481` enables `retained-ranks` on that control. It is an
  opt-in branch, kept separately so this registration can be reviewed
  without landing either decoder on the default branch.
* Both arms use Rust 1.99.1 (58cf8f9c3), locked release with no extra
  flags for default, and `-C llvm-args=-x86-branches-within-32B-boundaries`
  for jcc32. [child.sh](child.sh) compiles the same [clock](clock.rs)
  against each **role** using `git archive`. The registration pin supplies
  only the harness. Ensure the two role commits are present before an
  offline dispatch. The script rechecks the compiler, build identity and
  cached binary checksum at validation. Every rebuild is under `target/`.
* The [pre-kernel forecast](https://github.com/lmmx/mibz2/blob/55b48ede5fa32f5be0ef3c8730ac4007559ab5cb/research/composition-probes/rank-gap-streams/results/rust-1.99.1/prediction.json)
  is entirely from Rust 1.99.1. The measured #3772 10T wall is 101.13 ms.
  #3780 is conditional. The [worker readback](https://github.com/lmmx/mibz2/blob/14207e8f6ba17147a2d601dce7a2a9ace54e7650/research/composition-probes/rank-gap-streams/results/rust-1.99.1/worker.json)
  comes from one local CPU. Held-out ratios were 0.94983 and 0.92199,
  respectively. Default all-block round sums gave 1.0249 despite a 0.98176
  paired median, so the physical run is material. The earlier Rust 1.90
  pilot does not contribute to this prediction.

| Build | #3780 estimate | Delta | Candidate estimate | Forecast ratio | GB/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| default | 95.79 ms | −3.551 ms | 92.239 ms | 0.96293 | 9.094 |
| jcc32 | 96.79 ms | −3.026 ms | 93.764 ms | 0.96874 | 8.946 |

## Decision frozen before dispatch

Use [the schema-2 plan](../../bench/cooperative/bench-retained-rank-i9.json).
Wikidata level 9 repeated four times in memory on the i9-10900K, ten
threads, same full-decode sink, same placement. Two batches, one discarded
warm-up round per batch, eight scored rounds per batch, four arms, global
rotate-and-reverse order. The cap is 850 seconds per batch and 1,200
cumulative workstation seconds. The worker stack and split queue are
present in all four arms.

Each child prepares the identical compressed data and performs one warm
decode. Wall, process CPU and process high-water RSS through the timed decode
are reported. CPU uses `/proc/self/stat` user plus system ticks including all
threads, at the system clock tick resolution. RSS includes preparation and
the warm pass. The timer covers the full par_fused decoder through its return,
block and stream CRCs, delivery of 838,800,784 bytes in 1,724 blocks, and a
sum of chunk endpoints. A third, untimed decode checks all bytes via a
fixed reference digest generated from the system decoder with [reference.rs](reference.rs)
and checks the same endpoints. Separate correctness checks compare bytes
directly. Reject fallback or an unexpected digest.

Score complete, verified evidence only. Compare candidate/control per round
within each build. **KEEP for integration study** if the median paired
default wall ratio is at most 0.99 and the corresponding aligned ratio
is strictly below one. Otherwise **STOP**. A contract failure stops the
experiment. Partial or invalid measurements cannot establish a gain.
Report both medians, aggregate ratios, wins, absolute GB/s, CPU, peak
memory and differences from the pinned prediction. Explain discrepancies
above two percentage points. This screen cannot decide adoption.

## Reproduction

From the repository root with both commits available and the pinned
`corpora/wikidata.bz2`, run the following in a clean scratch directory
created by `mktemp`. A dry run builds the measured arms and validates each
global round range through the compiled harness. It times no decodes.

```sh
P=research/retained-rank-transfer
B=6efb039ecb2ed8d5ecc57b51a078aac3f16a36de
C=b607368cb83d9449b9428da01ed86b6e6b2c4481
D=$(mktemp -d)
mkdir "$D/base" "$D/candidate"
git archive "$B" Cargo.toml Cargo.lock README.md rust-toolchain.toml src examples benches tests | tar -x -C "$D/base"
git archive "$C" Cargo.toml Cargo.lock README.md rust-toolchain.toml src examples benches tests | tar -x -C "$D/candidate"
bash "$P/checks/build.sh" "$D/base" "$D/candidate" "$D/bin"
python3 -B "$P/checks/check.py" "$D/bin"
bash "$P/checks/blocks.sh" "$D/bin"
python3 -B "$P/checks/mutate.py" "$D/candidate"
rustc --edition=2021 -O "$P/reference.rs" -o "$D/reference"
bzip2 -dc corpora/wikidata.bz2 | "$D/reference"
just validate-bench-retained-rank-i9
```

Read a final downloaded bundle with `python3 -B bench/cooperative.py
--verify-bundle BUNDLE` and run `python3 -B research/retained-rank-transfer/score.py
EXTRACTED_DIRECTORY READY_SHA` against the matching registration checkout.
See [contract and evidence](checks/README.md).
