# Replay the comparisons

The research code and observations are pinned at
`6e8cda9f8f41f9ec89f989a4656c652166818fde`, based on
`b3770017298f3418def43242cd04c4d6223c5206`. The Git tree of `data/`
is `89ccc7c35aea45dbade08aaaa5e85f76c103acbc`. The observation files
contain process measurements, fixture digests and aggregate counts.
No decoder uses a timing file, a reference output or precomputed block
positions to predict work.

## Inspect without running a benchmark

Run at repository root with Python 3.11 or later, assertions enabled.
The results scripts use only the standard library.

```bash
set -euo pipefail
D=research/composition-probes/borrowed-mask-tour
T=target/borrowed-mask-tour
python3 "$D/replay.py" | diff -u "$D/data/images.txt" -
python3 "$D/score.py" primary prefix plain stream open rescan
python3 "$D/score.py" slim-all prefix plain open
python3 "$D/interaction.py" | diff -u "$D/data/interaction.txt" -
python3 "$D/replicate.py" | diff -u "$D/data/replicate-summary.txt" -
python3 "$D/sensitivity.py" | diff -u "$D/data/sensitivity.txt" -
python3 "$D/verify_stage.py"
```

The audit reconstructs the randomized order, including the first byte
check and every subsequent reversal. It checks the actual route, CPU
mask, thread count, length, result counts, nonzero costs, one binary
digest per image and user plus system CPU where available. The last
command reconstructs 32 source trees in temporary storage and compares
their hashes to [staged.sha256](data/staged.sha256). It requires the
base's `src/` and the two borrowed builders. If the tree has moved on,
use the pinned research revision in a separate checkout. Staging hashes
cover each entire library source tree and the serial driver. Exact binary
hashes are also affected by the source path, line tables and the version
of the main program. For the original multi-mode main, the prefix trials
through section 13 used the version at `eab3250c0`, section 14 at
`15da3647f`, and sections 15–17 at `fa5616073`. Later modes are gated at
compile time. The standalone images use [slim.rs](slim.rs).

## Rebuild

This was Linux 6.18.64 x86-64, glibc 2.41, Rust 1.99.1
(`58cf8f9c3`, LLVM 23.1.1), on a Xeon Platinum 8573C VM with five
visible CPUs and four CPUs of quota. CPUs 0, 2 and 4 are the three
distinct reported L2 domains. The kernel's transparent huge page setting
was `madvise`. Only H-suffixed children get
`GLIBC_TUNABLES=glibc.malloc.hugetlb=1`. Run with an ordinary environment
without preexisting allocator overrides. There is no system setting
change. A different allocator, kernel or topology is a different regime.

The scripts use [the #3200 builder](../out-tail-packed-tour-inline-flat/build.py),
the [#3429 worker overlay](../whole-pool-parallel-copy/stage.py) and the
real library. All generated Rust and binaries stay in `target/`. Flags
are Rust 2021, opt level 3, one codegen unit, embedded bitcode, line
tables, fat LTO at link, `pooled-division` and `out-scratch-flat` in
both arms. The library gets `mtf-fold` only for the early fold probes.

```bash
bash bench/corpus.sh
python3 "$D/input.py"
(cd "$T" && sha256sum -c -) < "$D/data/inputs.txt"
cargo run --locked --release --example ab -- gen "$T/guards" 8
(cd "$T/guards" && sha256sum -c -) < "$D/data/guards.sha256"
for name in onebyte pattern random records runs text; do
    lbzip2 -dc "$T/guards/$name.bz2" > "$T/guards/$name.raw"
done
for ext in bz2 raw; do
    for i in {1..8}; do cat "$T/guards/text.$ext"; done > "$T/guards/textx8.$ext"
done
python3 "$D/build.py" stock dispatch dispatchreference
python3 "$D/slim.py"
```

The source is [the pinned Wikidata input](../../../bench/wikidata.json).
`input.py` checks SHA-256 first and splits at six real end-of-stream
boundaries using independent Python bzip2 decoding. The two halves
produce 106,200,085 and 103,500,111 bytes. `slim.py` checks that the
joined compressed bytes match the complete original. The six synthetic
files are the ordinary scale-8 `ab gen` guards. The additional text
case concatenates eight copies of that generated stream.

## Execute the whole-output trials

```bash
python3 "$D/replay.py" --run primary replicate slim-all slim-runs slim-pattern slim-records
```

Each invocation prints a fresh `BORROWED_RESULTS` directory. Supply
that path as an environment variable to the scoring commands to inspect
a new run. The committed data are the default for scoring without it.
`--help` lists all cells. [replay.py](replay.py) specifies each mode,
order seed, input, count, CPU mask and number of rounds. Use the other
builds only for their respective cells.

| Build | Cells or roles |
|---|---|
| `stock` | All `plain` controls are linked against the unpatched library. |
| `packet`, `packetgrid` | `handoff`, `equal` respectively. `base` uses complete block jobs. `pair` may attach a tiny successor. Suffix 0 selects inline copying. |
| `dispatch` | `primary`, `port*`, `confirm2`, `guard-*`, `check-*`, `pages`. `stream` is stock inside that image, `open` forces Open workers and `rescan` discards the decision prefix. |
| `dispatchslots` | `slots`. For instance `d3c1` means three whole-block workers and one copier, plus the caller. |
| `dispatchassist` | `assist`, `reallocate`. Suffix q tries the bounded queue before helping. Suffix z uses a rendezvous. |
| `dispatchreference` | `replicate`. Prefix d selects the pool and o the Open stream, with explicit counts. |
| `slim.py` | `slim-*`. One API path in each separately linked executable. |

A row is one fresh child. The first invocation of each arm on each
input checks the full reference bytes outside the clock and has no
timing row. Later calls are measured through return, including all
fallback work, worker joins, ordered CRC checks, first touch, output
assembly and shrinking. The child reports the returned length and
whether the pool completed. The parent uses `wait4` for CPU, RSS,
faults and switches. Process CPU also includes input I/O, teardown and
reporting. API wall excludes those. No failed sample or outlier was
removed. Pair whole rounds before taking the median. The interval
uses 10,000 paired bootstrap medians with seed 3200. The extra
sensitivity calculation keeps each order and its reverse together.
These intervals describe these runs, without multiplicity adjustment.

## Verify exactness

```bash
python3 "$D/packet_guard.py" dispatch:prefix dispatch:rescan dispatch:open
rustc --edition=2021 -O --extern "mibz2=$T/stock/libmibz2_stock.rlib" "$D/gaps.rs" -o "$T/gaps"
"$T/gaps" "$T/train.bz2" | diff -u "$D/data/gaps.tsv" -
python3 "$D/deep.py"
python3 "$D/pressure.py"
taskset -c 0,2,4 python3 "$D/stress.py" --dispatch
```

- [Independent fixtures](data/dispatch-guard.txt) compare all returned
  bytes for valid cases and hash complete formatted errors against stock.
  Only one of these 63 valid inputs qualifies for the prefix. The 246
  malformed small tests mainly exercise refusal. The [deep checks](data/deep.txt)
  operate on inputs large enough to enter real speculation. They place a
  real probe just before, on and after the seam and corrupt early through
  final tables, block CRCs, stream CRCs, truncations and trailers. The
  diagnostic driver also measures the prefix alone.
- [Additional staged tests](admission.rs) inject known markers at every
  bit distance from 1 to 32 at the sample and stripe seams. The result
  must equal an independent single-worker finder call, including the tail.
  Mixed BZh levels, empty members, an expanding final member and corrupt
  tails exercise the admitted path and exact fallback with 2–4 workers.
  The 680 MiB address-space [check](data/pressure.txt) hashes the entire
  output externally. It constrains only its child processes.
- The [native suite](data/library-tests.txt) passes with the benchmark
  affinity. Unrestricted, the existing topology assertion fails on
  both stock and staged code because the allowed CPU mask is wider than
  this VM's quota. Compare the stock test with and without `taskset` using
  `cargo test --locked --lib --features pooled-division -- --exact parallel::plan_tests::the_policy_here`.
- After building `dispatchassist`, `python3 "$D/stress.py"` runs the existing
  assembly and pool tests twice with fixed submission policies. No new
  unsafe code. The destination is carved once. A failed `try_send`
  returns ownership of that exact piece, the pending count is decremented,
  and the original synchronous writer places it before any advance. All
  successfully submitted writers are joined before commit. This staged
  experiment has no safety or production approval.

## Reproduce the earlier eliminations

The [log](LOG.md) specifies the sequence, observed costs and cutoffs.
Generate fresh tables away from the archive. The per-window harness
adds its own stock control. The joined harness takes it explicitly.

```bash
export BORROWED_RESULTS="$(mktemp -d "$T/serial.XXXXXXXX")"
python3 "$D/build.py" stock_diag borrow grow borrow_diag grow_diag price unit8 unit16 unit8_diag unit16_diag fast16 fast32
python3 "$D/build.py" fold foldgate foldslot foldslotonce foldslotmask foldslotoncemask
python3 "$D/build.py" cutprice cutbound cutholes cutboth cutmerge cutguard cutblend
python3 "$D/grid.py" mask stock borrow grow stock_diag borrow_diag grow_diag
python3 "$D/grid.py" units stock unit16 unit8 stock_diag unit16_diag unit8_diag
python3 "$D/pairs.py" local unit8 unit16
python3 "$D/pairs.py" fast fast16 fast32 --rounds 6
python3 "$D/pairs.py" folds fold foldgate foldslot --rounds 6
python3 "$D/pairs.py" recover foldslot foldslotmask foldslotonce foldslotoncemask --rounds 8
python3 "$D/grid.py" recheck stock foldslotoncemask --rounds 24 --copies 1
python3 "$D/grid.py" cuts stock cutbound cutholes cutboth --rounds 6 --copies 1
python3 "$D/grid.py" cut2 stock cutmerge cutguard cutblend --rounds 6 --copies 1
python3 "$D/grid.py" linkconfirm stock cutboth cutblend --rounds 24 --copies 1
python3 "$D/check_links.py" cutboth cutblend
python3 "$D/guards.py" borrow grow unit16 unit8 fast16 fast32
python3 "$D/routes.py" fold foldgate foldslot foldslotonce foldslotmask foldslotoncemask
bash "$D/ir.sh" stock cutbound cutholes cutboth cutmerge cutguard cutblend
unset BORROWED_RESULTS
```

The last command before `unset` uses Callgrind 3.24 with branch
simulation on the first stream, including verification. Instruction
and simulated miss counts are diagnostics. The exhaustive splice
test [checks 31,287 order and width combinations](data/splices.txt).
The serial and Vec studies use distinct images. No rejected kernel is
silently included in a later timing.
