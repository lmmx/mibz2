# Reproduce the record

Use Linux x86-64. Analysis uses Python 3.12 and the standard library.
The first command needs only the evidence checkout. No hardware,
network or VM timing is required for the offline evidence audit.
It checks [file digests](data/SHA256SUMS) before analyzing the tables.
The manifest excludes itself, the [audit transcript](data/audit.txt) and
the ignored local cache of decoded events. Use ordinary Python with
assertions enabled. The quick audit does not need to decompress the
event archive.

```bash
set -euo pipefail
P=research/composition-probes/c4-whole-service
python3 "$P/audit.py"
```

To compare directly with the original sources, make the objects below
available locally, then run `python3 "$P/audit.py" --sources`.

| Pin | Use |
| --- | --- |
| 139e39d32f452fc86df4fcc0b93f2b9b2301da32 | v0.5.42 and py-0.5.42 peeled, all decoder code |
| f08bbb9ce5a356815563b69ca782af39efb44417 | master at entry, whole calibration and published receipt |
| 1812689a95111c8b0d23be76f0966479d05539f1 | worker-return-cost, #4232 counts and guard definitions |
| 21f17ee6f953542e4b5af5fb3642739f47c90245 | bench-data, primary windows and separate h06 prefix |

[evidence.py](evidence.py) checks the release tar SHA against its sidecar,
selects only the 24 whole ×4 rows, checks size and digest, and extracts
the physical whole calibration. It checks that the previous D and J
graph ledgers agree. The first screen is [budget.txt](data/budget.txt).
The staged price is [pricing.txt](data/pricing.txt).

## Rebuild all timing and forecast tables from raw events

These commands write the derived tables, so run them on a clean copy of
the evidence. The archive is reversible. Per-thread timestamps and CRC
counters are delta coded, transposed into little-endian byte planes,
then xz-compressed by series. The [index files](data/events/) give all
lengths and SHA-256 digests of the original uncompressed stderr. The
unpacker verifies each before it writes the ignored local gzip cache.

The [clean replay](data/replay.txt) used a new directory with just this
subtree from `git archive b63809724`. It unpacked 258 clock streams.
The 216 stage ledgers are for the direct Wikidata series, including
×1 and h06 checks. The remaining 42 streams cover non-Wikidata checks
and pressure cases. Rebuilding the tables and comparing to the original
with `cmp` matched all 14 files, including both compressed per-block
tables, the paired statistics and the 360 physical projections. The
finished record adds the source and suite audits below.

```bash
python3 "$P/raw.py" unpack
python3 "$P/reduce.py"
python3 "$P/routes.py"
python3 "$P/analyze.py"
python3 "$P/pricing.py" > "$P/data/pricing.txt"
python3 "$P/count.py"
python3 "$P/guards.py" > "$P/data/guards.txt"
python3 "$P/audit.py"
git diff --exit-code -- "$P/data"
```

* [main](data/main.tsv) and [over](data/over.tsv) have the 2 × 2
  experiment and stock controls. [dose](data/dose.tsv) holds the
  separately frozen larger perturbation. In dose, extra=1 denotes four
  **additional** passes, elsewhere one. Prep=1 places the page treatment
  before the epoch and inside the API timer.
* The call ledger records raw API ns and changes in process minor and
  major faults and user and kernel ticks (100 Hz here). VmHWM is KiB
  sampled before verification. Process ns, total user/system microseconds,
  steal ticks and cgroup throttling are broader diagnostics covering child
  execution, including verification. None of these replaces the API timer.
* [timeline.py](timeline.py) checks ownership, call order, sizes and CRC
  coverage. It converts clocks to additive per-job CPU components.
  service-*.tsv and [cells](data/cells.tsv) use ns unless a column is a
  count, ratio, percentage or explicitly labelled otherwise. The cells
  file gives medians unless marked mean, min, max or MAE. blocks-*.tsv.gz
  give per-index timing medians for the W4 and W10 one-pass fresh cells.
  The trace-only post marker extends through the sampling of procfs
  after the timer. Use extern (API minus preparation and epoch) for
  paid time outside the epoch.
  A mixed route can yield different medians of plan and finish than
  the median of their sum. Runtime replay uses the individual jobs.
* [pairs](data/pairs.tsv) uses ms, ratios and counts. For remove rows
  the one-pass arm is the numerator. For prepay rows P=1 is the numerator.
  A positive difference means savings in that numerator. CPU / W here
  is decode pool CPU. The touch workers have their own column. The
  operator gate applies to the removal rows. The series and numerical
  comparison order are explicit in [collect.py](collect.py) and
  [analyze.py](analyze.py).
* [forecast](data/forecast.tsv) uses physical core ms or wall ms.
  Phase means source of VM block weights. Every physical scenario uses
  W10. The baseline consistency column applies to the entire shape.
  The raw uncorrected transfers are kept, including all failures.

## Repeat the experiment on a comparable VM

Use a disposable worktree with the objects above, rustup toolchain
1.99.1, locked crates, GNU objdump, taskset, libbzip2, lbzip2, AVX2,
carryless multiply and a cgroup-v2 CPU controller. Use the CPU set
appropriate to the host for the quota-matched tests. The recorded VM
had 0–4 available and a 4.0 quota. The timing driver inherits affinity.

```bash
set -euo pipefail
P=research/composition-probes/c4-whole-service
W=$(mktemp -d)
git worktree add --detach "$W/checkout" HEAD
cd "$W/checkout"
mv "$P/data" "$W/record"
python3 "$P/evidence.py" "$P/data"
python3 "$P/evidence.py" > "$P/data/budget.txt"
bash "$P/build.sh" "$W" stock diagnostic census dose
(
    cd "$W/stock"
    RUSTFLAGS= cargo +1.99.1 build --locked --release --example windows --target-dir "$W/stock-D"
)
mkdir -p corpora
git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows/wikidata-20261019 |
    tar -xf - -C "$W"
python3 bench/wikidata.py build bench/wikidata.json "$W/windows/wikidata-20261019" \
    "$W/stock-D/release/examples/windows" corpora/wikidata.bz2 > "$P/data/corpus.txt" 2>&1
python3 "$P/inputs.py" "$W/inputs" > "$W/fixture-digests.tsv"
cmp "$W/fixture-digests.tsv" "$P/data/inputs.tsv"
python3 "$P/identity.py" "$W" > "$P/data/code.tsv"

# Run the timing series with no builds or analyses in competition.
python3 "$P/collect.py" "$W" "$W/inputs" "$P/data" main over guards checks verify
python3 "$P/collect.py" "$W" "$W/inputs" "$P/data" dose
python3 "$P/count.py" "$W" "$W/inputs" > "$P/data/census.txt"
python3 "$P/errors.py" "$W" "$W/inputs" base
python3 "$P/errors.py" "$W" "$W/inputs" dose
bash "$P/tests.sh" "$W" "$W/inputs"
bash "$P/topology.sh" "$W" > "$P/data/topology.txt" 2>&1
python3 "$P/sources.py" "$W" > "$P/data/sources.txt"
python3 "$P/raw.py" pack
python3 "$P/reduce.py"
python3 "$P/routes.py"
python3 "$P/analyze.py"
python3 "$P/pricing.py" > "$P/data/pricing.txt"
python3 "$P/guards.py" > "$P/data/guards.txt"
```

[Build logs](data/builds.txt) include the preliminary diagnostic compile
check and all eight release builds. The isolated topology probe
reproduces the original host-policy issue.
The original unpinned full test invocation was the version of tests.sh
at 050199478. Only functional jobs and smoke checks overlapped builds
in the recorded series. [smoke.txt](data/smoke.txt) is excluded. No
correctness-only wall measurement was used as a timing replicate.

The audit verifies this particular record, including its baseline
compatibility counts. A new run has different service, scheduling and
addresses and can have different transfer failures. Do not require new
performance data to reproduce a particular forecast or verdict. The
recorded dumps, code signatures and decision rules remain separate.
