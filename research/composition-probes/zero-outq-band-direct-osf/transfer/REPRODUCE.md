# Running the transfer check

Run from the repository root, Linux x86-64, Rust 1.99.1, Python 3.11+
and GNU userland. All compilation, corpora and raw trace addresses stay
in the clone's ignored `target/`. The scripts place measured data in
`transfer/logs/`. For a repeat use the fresh directory selected below and keep the
tracked evidence unchanged.

## Pins

Fetch the historical PR branches if these objects are absent. They are
build inputs. The executable harness checks out paths by immutable
commit, even if a branch has gained commits. A normal checkout of the
current product is not the control.

```sh
git fetch --no-tags origin refs/heads/bench-data:refs/remotes/origin/bench-data
git fetch --no-tags origin refs/pull/3485/head:refs/remotes/origin/inspect/3485
git fetch --no-tags origin refs/pull/3497/head:refs/remotes/origin/inspect/3497
git cat-file -e 36f630fede3cc69cb7c5995becd1f69a59a372b8^{commit}
git cat-file -e c779ca58b06e8719558da6157c65074bbeeeb51a^{commit}
git cat-file -e d8a9c63b2eb412795eef631e38c6a952fe215246^{commit}
D=research/composition-probes/zero-outq-band-direct-osf/transfer
T=target/placement-audit
W=target/simd-cert-2l/corpus
export MIBZ2_TRANSFER_LOGS="$PWD/$T/rerun"
mkdir -p "$W" "$T" "$MIBZ2_TRANSFER_LOGS"
```

For the input assembler only, build a stock helper. The benchmark
binaries use independent staged builds. The helper verifies all twelve
original raw windows from bench-data and the final compressed digest.
If bench-data has advanced, the original commit was
`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`.

```sh
rustc --edition=2021 --cfg 'feature="out-scratch-flat"' -Copt-level=2 \
  --crate-name=mibz2 --crate-type=rlib src/lib.rs -o target/libmibz2.rlib
PYTHONPATH=research/composition-probes/simd-cert-adaptive-two-lane-entropy \
  python3 -B -c 'from pathlib import Path; from make_corpora import ensure_wikidata; ensure_wikidata(Path("target/libmibz2.rlib").resolve())'
python3 -B "$D/data.py" > "$MIBZ2_TRANSFER_LOGS/inputs.txt"
python3 -B "$D/build.py" ceiling
"$T/ceiling/decode" 10 "$W/wikidata.bz2" "$W/wikidata.raw" 2> "$MIBZ2_TRANSFER_LOGS/ceiling.txt"
```

A mass row contains n, edited length, m, worst page bytes, live
dictionary payload and edit count. Count rows by the tag. Worker logs
are unordered. Only proceed past [the gate](PLAN.md) on passing totals.

## Inherited storage checks

The independent native audit uses the private generated crate. Its
`MIBZ2_AUDIT_ARM` applies only to the audit executable and never selects
the paid arm. The paid legacy executable sets `u3_full` once in main.
For Miri use a separate installed nightly with miri and rust-src plus
its standard sysroot. The test's original single-mode main is at
`2c321717e0df25816702de2a93ef47a6b224c519`. The later native arm
selector is conditionally absent under Miri.

```sh
python3 -B "$D/build.py" audit
"$T/audit/audit"
python3 -B "$D/mutate.py"
cargo +nightly miri setup
for part in queue_miri tour_miri
do
  "$(rustup which --toolchain nightly miri)" \
    --sysroot "$(cargo +nightly miri setup --print-sysroot)" --edition=2021 \
    --cfg 'feature="out-scratch-flat"' --cfg "$part" \
    -Zmiri-strict-provenance "$T/audit/src/lib.rs" || exit 1
done
```

## End-to-end calls

The full early-cut library suite runs first. Under heavy shared load the
late cut then runs both ticket tests as a standalone binary, and the
inherited control runs its independent audit. These extra checks use opt 1
to avoid compiling the entire library test harness another two times.
The standalone measured build always uses opt 3. It uses rustc and the default out-scratch-flat
feature. For the staged unit tests, fetch the locked cargo dependencies
once and select CPU indices available on the host. Only the unit tests
use restricted affinity. `--witness` creates separate unscored binaries.

```sh
cargo fetch --locked
CARGO_BUILD_JOBS=1 MIBZ2_PROBE_ARM=u3_full taskset -c 0-3 \
  python3 -B "$D/build.py" --tests early late legacy
python3 -B "$D/build.py" vm stock legacy ew early late
python3 -B "$D/build.py" --witness vm stock legacy ew early late
python3 -B "$D/check.py" cases
python3 -B "$D/check.py" full
python3 -B "$D/check.py" witness
python3 -B "$D/check.py" alloc
```

The last command needs strace permission for this process's own
children. The histogram groups successful virtual-memory operations by
arm, syscall, size, new size for mremap, and multiplicity. Failed calls
have a separate label. It includes input, stack, thread-arena reserves,
teardown, and the final allocation. It cannot count every suballocation
inside an allocator arena. The storage witness separately records
sums of plan payload capacities over handoffs. Those sums include
capacity reused between plans. They are neither live peaks nor
allocation volume. The fields after name, width and arm give total n,
edited bytes, total m, sum and maximum of ticket vector capacities in
bytes, peak single worker queue capacity, pages at plan time and at
finish time, and peak single tape capacity in bytes. A ticket and tape
also own fixed metadata, e.g. 96 segment entries. A width of zero in
the route column means public fallback.

## Paid comparison

Use the same cooperative lock for all processes on one host. The
measurement script also accepts individual group indices 0 through 6.
It refuses to overwrite raw run logs. Start each group only once.

```sh
flock /workspace/peers/paid.lock python3 -B "$D/measure.py"
python3 -B "$D/score.py"
```

All groups pay for a fresh process per arm. The driver reads the entire
compressed input first. API time starts before `decode_parallel` and
ends on return. Through-sum adds one /proc snapshot and LE64 folding
across the actual Vec with any short tail added bytewise. The timed
driver never reads the plaintext reference. Input and output of every
arm are checked against the independently generated length and fold,
following a full-byte comparison before the trials. The parent records
process elapsed including startup, input and drop. Its wait4 counters
are whole-process user and kernel seconds, peak RSS in KiB, faults
and context switches. Inner CPU uses /proc process ticks. With 100 Hz
ticks, short guards need the finer wait4 totals. Cgroup CPU minus child
CPU approximates competing work in the interval, with asynchronous
accounting error. It is a diagnostic, never an exclusion criterion.
Round -1 warms each arm. The remaining matched rounds use a shuffle and
its reverse. The scorer verifies the entire order and checks all lengths
and folds before computing descriptive paired log intervals.

## Shape of the retained checks

The checks were split as the binaries became available. The five
[initial ×4 receipts](logs/preflight-x4.txt) transcribe the labels,
lengths and fold fields from standalone calls. All used the exact
raw comparator argument, like this example.

```sh
"$T/early/decode" 10 "$W/wikidata_x4.bz2" "$W/wikidata.raw"
```

The later `full-ew-*` file includes the sixth ×4 comparison. A rerun of
`check.py full` does them all, including the shorter guards. The packet
was built independently in a second directory using the same
`malformed()` function to unblock checks while the other corpora were
being generated. All packet digests must match the last line of
`inputs.txt`. The three `cases-*` files split the six arms. Each invocation
used a new VM width-one reference, then compared every byte or error.
`check.py cases` repeats the complete set. Likewise the unscored
`witness` and `alloc` checks can be split by `--arms`, and `witness`
by `--names`. An exact source, compiler, command and binary fingerprint
allows an already built route witness to be reused in this target
directory. No timed decoder uses this cache.

For the additional native coverage build the standalone audit at opt 1.
Each named mode gets a fresh process. The recorded native comparison
used the version of `audit.rs` in `c97a2ffa48f8cc98447a8b6d7737a9fe49f48cdc`.
The later efficient slice comparison checks the same bytes.

```sh
rustc --edition=2021 -Copt-level=1 -Ccodegen-units=1 \
  --cfg 'feature="out-scratch-flat"' "$T/audit/src/lib.rs" -o "$T/audit-other"
for arm in m2a m2b u2_uninit u2_full u3_outq u3_full
do
  echo "$arm"
  MIBZ2_AUDIT_ARM="$arm" "$T/audit-other"
done
```

For the two recorded focused library subsets, after the early release
test binary exists use its actual filename from cargo's output or the
following filters in the staged directory. The late standalone
assertions are the `--tests late` command above.

```sh
(
  cd "$T/early-tests" || exit 1
  for part in open::ticket:: placed::contiguous::
  do
    taskset -c 0-3 cargo test --release --offline --locked --lib -- \
      --test-threads=1 "$part" || exit 1
  done
)
```

### Exact source identity

[The measured crates](logs/paid-sources.txt) are fingerprinted with
the same path and byte hashing as [the native mirror](unforced.py).
I compared every staged Rust file between each direct arm and the
corresponding native mirror. All differences are the one admission
line and, in early only, an additional `#[cfg(test)]` module. The
first early build was staged before those two tests were added. The
test module is excluded in every timing build. The regenerated early
crate does have later source line numbers in its tape impl. For the
exact historical early source, including line numbers, use this
replacement for the ordinary early build command in a fresh target.

```sh
python3 -B "$D/build.py" --stage-only early
python3 -B - "$T/early/src/open/ticket.rs" <<'PY'
from pathlib import Path
import sys
path = Path(sys.argv[1])
s = path.read_bytes()
start = s.index(b'#[cfg(test)]\nmod tests {')
end = s.index(b'impl Tape {', start)
path.write_bytes(s[:start] + s[end:])
PY
driver=$PWD/$D/driver.rs
(
  cd "$T/early" || exit 1
  rustc --edition=2021 -Copt-level=3 -Ccodegen-units=1 -Clto=fat \
    --cfg 'feature="out-scratch-flat"' src/lib.rs --crate-name=mibz2 \
    --crate-type=rlib -o libmibz2.rlib &&
  rustc --edition=2021 -Copt-level=3 -Ccodegen-units=1 -Clto=fat \
    "$driver" --extern mibz2=libmibz2.rlib -o decode
)
```

The VM context source digest equals the native stock digest. No
other differences in any Rust source file were found.
