# Reproduce and inspect the evidence

Run at the source revision in `results/environment.json`, with pinned
rustc 1.99.1, Python 3.12, GNU binutils, and the locked crates available.
The raw windows of Wikidata come from the bench-data branch at
`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`. The reconstruction checks
every input digest, reconstructs whole blocks and the combined CRC,
then compares the composed stream against the repository's corpus hash.
The four copies are decoded independently on each call. Each process
receives just one compressed stream and produces its own result.

## Read the frozen comparison

```sh
p=research/composition-probes/bwt-interval-rle1-tilecrc-spell/placement
python3 "$p/score.py"
```

The scorer checks protocol order, all 56 launches, every status,
validation hashes, folds, sizes, widths and output capacities before
calculating geometric means and the paired log intervals. Each row
appears exactly once. The paired primary observations are the eight
within-round ratios in launch order for each contrast. The consumption
comparison includes a complete read of the output via wrapping addition
of all little-endian u64 words including a zero-padded tail. This is a
cheap witness on the timed calls. The separate exactness check reads and
hashes every byte from stdout against Python bz2 or the pinned SHA-256.

## Rebuild without changing the evidence

Start at the repository root with a fresh target directory. The build
script stages each arm under target/interval-placement and replaces
only those temporary crate directories on a rebuild. S and B use the
same release controls as the first unmeasured prototype. E, Q, T and
the five audit builds are under the bounded subdirectory. Plain rustc
applies the release profile from Cargo.toml to the temporary crate with
its driver at the root. Each build checks that the source tree and
Cargo files agree with 36f630fede3cc69cb7c5995becd1f69a59a372b8.

```sh
set -eu
p=research/composition-probes/bwt-interval-rle1-tilecrc-spell/placement
t="$PWD/target/interval-placement"
export PLACEMENT_OUTPUT="$t/recheck"
mkdir -p "$PLACEMENT_OUTPUT"
git fetch origin refs/heads/bench-data:refs/remotes/origin/bench-data
python3 "$p/opportunity.py"
python3 "$p/corpus.py" > "$PLACEMENT_OUTPUT/inputs.txt"
cmp "$p/results/inputs.txt" "$PLACEMENT_OUTPUT/inputs.txt"
python3 "$p/compile.py" S B E Q T
python3 "$p/compile.py" --quick --audit S B E Q T
python3 "$p/binary.py"
python3 "$p/verify.py"
python3 "$p/differential.py" --tiny
python3 "$p/differential.py"
RUSTFLAGS='--cfg arm_ew_full --cap-lints=allow' taskset -c 0-3 cargo test \
  --manifest-path "$t/bounded/Q/Cargo.toml" --target-dir "$t/unit-target" \
  --offline --locked -j1 --release --lib --features pooled-division \
  -- --test-threads=2 open:: > "$t/unit.log" 2>&1
python3 "$p/testrecord.py" "$t/unit.log"
```

The test affinity above uses four CPUs from the five visible in this
VM. Only tests use it. The measured processes inherit the full mask.
The recorded tests used an identically staged Q at bounded/unit to
avoid colliding with concurrent release builds. The same release test
binary also supports running the full library suite by omitting the
`open::` filter. The frozen preflight requires the active Open tests.
The standalone verification can equivalently be split by `verify.py --prepare ARM ...`
and collected with `verify.py --collect`. Each intermediate check is
addressed by SHA-256 of the executable and input, and dispatch mode.
The initial 185bfc0a6 release controls were kept fixed while rebuilding
the bounded queues. The temporary binary paths and debug tables can
affect a rebuild's exact byte hash. The binary report also records the
.text hash, symbol sizes and selected instruction counts. Opcode
presence alone cannot verify which path actually executed.

The early staging script reused scratch directories (including S and
B) for later audit compilations. Each executable itself had a distinct
path and digest. The current script separates all audit paths. To
check the release controls independently, reproduce the same release
build in a second path. Compare the section identified by readelf in
`binary.py`. On S both 890,278-byte text sections were identical, as
were the 897,974-byte text sections on B. The [S](results/control-S.txt)
and [B](results/control-B.txt) rebuilds each had a different file digest.
Neither entered timing. To reproduce the second location after the
primary builds above, use the following optional check.

```sh
PYTHONPATH="$p" python3 -c '
import compile as c
c.OUT = c.STAGE
for a in ("S", "B"):
    c.compile_arm(a, False, False)
'
for arm in S B
do
  objcopy -O binary --only-section=.text "$t/$arm.exe" "$t/$arm.text"
  objcopy -O binary --only-section=.text "$t/bounded/$arm.exe" "$t/bounded/$arm.text"
  cmp "$t/$arm.text" "$t/bounded/$arm.text"
  sha256sum "$t/$arm.text" "$t/bounded/$arm.text"
done
```

## What the logs charge

A cooperative lock attempt with `flock -w 150 -E 75` on the shared
VM timed out at 15:27:08 UTC before running the driver. No environment
file, launch receipt or result table existed and the driver log was
empty. With several lock users and the bounded investigation deadline
approaching, the single grid ran as `python3 "$p/run.py"` **without
exclusion**. Other builds, tests and measurements could overlap. This
is a loaded VM comparison. Keep the process share of total cgroup CPU,
load and throttling deltas as diagnostics only. No correction for
interference or performance retries. A trial writes
a launch receipt first and uses exclusive file creation. Preserve every
sample, including slow and throttled ones.

* Every call asks for ten threads. Service mode forces the CPU topology
  used in the existing pool eligibility test. It runs the real public
  `decode_parallel` path on the VM. Selecting that mode and a one-time
  kernel/eligibility assertion precede timing. Native mode runs the
  unmodified dispatch. The service topology assertion checks
  the separate lending pool width of nine. Actual placement width is
  read back independently. A successful budget return records its chosen
  width and allocation in two atomic stores outside all block loops.
  Width zero means the public call used the ordinary shaped decoder.
* Compressed input is resident when the clock starts. API nanoseconds
  include scan, planning, dictionary and edits, queueing, all writes,
  integrity checks, refusal or retry, allocation, shrink and return.
  `wall_ns` continues through a second proc sample and the fold.
  `process_ns` also includes launch, file read, reporting and destruction.
* API user and system times are whole-process tick deltas from
  /proc/self/stat. Use the clock frequency in environment.json. Minor
  and major faults are the corresponding process deltas. The separate
  wait4 totals for CPU, faults, peak RSS (KiB) and context switches
  cover the child lifetime. For short guards the tick granularity can
  exceed the measured duration. Use process CPU in those summaries.
* The audit builds enable debug assertions and the ownership ledger.
  They carry no performance weight. On S, programs counts successful
  OSF walks. On B, it counts successful self-describing B3 walks with
  the stratified dictionary active. On E, Q and T it counts accepted
  edited jobs. Raw is the corresponding pre-expansion mass. Final
  counts only edited jobs. Tape counts the logical command pages handed
  to the pending queue by Q and T. Neither output bytes nor tape bytes
  are a measurement of DRAM traffic. The declines column counts
  rejected local program attempts above the size threshold.
* The ledger is sampled after joining all workers and before dropping
  the state or shrinking the result. Its total includes output budget,
  scanner boxes, symbols, run and inverse scratch, decoder and scheduler
  arrays, both dictionary pools, metadata, the queued or free byte and
  run buffers, and boxed programs. The metadata column is vector
  capacity only. Inline fixed arrays live in the decoder list. The
  peak_job and peak_buffers columns sample boxed programs on the job
  publication path. The latter excludes other workers' in-flight jobs.
  This count of named allocations excludes compressed input, transient
  earlier allocations, threads and stacks, allocator slack and the
  short-lived instrumentation itself. T can use 64 KiB of stack per
  active writer. RSS and faults are recorded on the release executables.
* Initial data in results/initial preserve a prototype, including
  non-exercising tiny input checks later supplemented by the full
  block family. For this initial ledger the B3 stratified slot and
  span pools were omitted, and the S and B walk counters were inactive.
  The final audits charge both pools and distinguish both controls'
  active walks. Empty ledger fields are shown as dashes.
* The two 323-case suites share some inputs, so their combined count
  describes executions. Each successful result is compared by full
  SHA-256 and fold. Errors compare all public fields including block
  and bit position. The last columns give the actual placement width
  for every release arm and the Q audit acceptance count on successes.
  Each family includes late checksum and truncation cases, and some
  changed padding still decodes successfully.

For the recorded checks the independent executable builds became
available at different times. The two generated families already
existed from the initial checks. To repeat those checks one binary
at a time, leave the generated files under target/interval-placement/edges.
Run the following in a fresh validation directory after rebuilding.
The two final tables have the same format as differential.py.

```sh
python3 "$p/recheck.py" --prepare Q Q-audit-dev S B
python3 "$p/recheck.py" --prepare T E
python3 "$p/recheck.py" --collect
```

This verifies every input SHA-256 against the initial table, reruns
every binary including S and B, compares its complete result to the
original stock result, and collects the observed route widths. Only
the untimed check uses this reference. No compressed-input identity
or previously decoded output enters a decoder.

## Post hoc CPU split

This diagnostic does not enter the frozen decision. To repeat it from
the raw user and system columns of the eight paired API timings, use
the checked-in results with no PLACEMENT_OUTPUT override.

```sh
unset PLACEMENT_OUTPUT
PYTHONPATH="$p" python3 -c '
from score import estimate, validate
d = validate()
for k in ["user", "system"]:
    print(k, estimate(*[[r[k] for r in d["wiki4", a]] for a in "QS"]))
'
```
