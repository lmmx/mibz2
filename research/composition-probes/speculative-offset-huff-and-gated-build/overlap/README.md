# Overlapping suffix replay

Work from the repository root in a clean checkout on Linux x86-64 with
BMI2 and AVX2. The original measurements used rustc 1.99.1, GNU objdump,
GNU nm, Python 3.12.14 and the pinned
0.5.31 tree. The only Rust dependency of the measurement code is the
clock used by the historical replay. The changed scanner is safe Rust
inserted into a private tree under `target/overlap`. The root decoder is
untouched.

1. Fetch the Git objects for `36f630fede3cc69cb7c5995becd1f69a59a372b8`
   and the `bench-data` branch. The measured `origin/bench-data` was
   `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`. The existing fixture
   builder checks the Git windows against `bench/wikidata.json`.
   Prefetch the locked root and probe dependencies if running offline.
2. Assemble the fixtures, clock and probes. `stock` uses the original
   scanner. `join` applies [graft.py](graft.py) and [join.rs](join.rs).
   The only other edits to these private copies are the common harness
   and two relaxed count stores at the successful end of the direct
   placement attempt. The test machine descriptor models eligibility
   only. No change is made to the actual CPU quota or worker count.

```sh
set -eu
r=research/composition-probes/speculative-offset-huff-and-gated-build
o="$r/overlap"
bash "$o/fixtures.sh"
RUSTFLAGS=-Ctarget-feature=+bmi2 cargo build --locked --offline --manifest-path "$r/Cargo.toml" --target-dir target/replay --profile release-fat --jobs 1
python3 "$o/build.py" oracle
target/overlap/oracle/probe target/fixtures/wikidata.bz2 0 215
python3 "$o/build.py" audit join stock
python3 "$o/check.py" join > target/overlap/check.csv
target/overlap/audit/probe target/fixtures/{wikidata,text,random,records,runs,pattern,onebyte,long256,short256}.bz2
python3 "$o/assembly.py" stock join
target/overlap/oracle/probe target/fixtures/wikidata.bz2 215 431
target/overlap/oracle/probe target/fixtures/wikidata.bz2 0 431 routes
```

3. See [check.py](check.py) for valid and malformed parity. Each compact
   stream serializes block starts and ends, CRCs, alphabet, origin, EOB,
   bytes and 256-patches. It includes stream ends. Both compact streams
   and full output are compared byte for byte. x1 and x4 also need the
   pinned hashes. The independent [synthetic writer](fixtures.py) checks
   both new fixtures with Python's libbz2 reader. The generated errors
   and the binary identities are in `target/overlap`. The separate audit
   build rechecks every active table against bitwise decoding with debug
   assertions on.
4. On a quiet machine, repeat the frozen matrix and score its raw rows.

```sh
python3 "$o/measure.py" run join > target/overlap/raw.csv
python3 "$o/measure.py" score target/overlap/raw.csv
```

Each row runs a fresh process with the compressed file resident. A scan
warms its own range, then times a second complete traversal with fresh
scratch, including stream transitions, building, staging and release.
A held scan finds its first boundary outside timing. No other positions
are supplied. `size`, `count_or_capacity` and `bit_or_sum` are the emitted
symbol count excluding EOB, block count and endpoint for scans. The x4
row times one complete ten-thread call through return, including
allocation and shrink, before checking its length, capacity and wrapping
little-endian 64-bit sum outside timing. `direct_capacity` is the chosen
destination budget, distinct from returned length. `workers` is the
number used by the successful direct path. Ineligible or refused attempts
report zero. `cpu_ns` is process CPU. `thread_ns` is caller CPU, the
primary metric for scans. It excludes the other API workers. Wall is
the primary x4 metric. Linux reports process high-water RSS (KiB) and
minor/major page-fault deltas. There is no allocator hook or PMU here.
The scorer uses median candidate/stock ratios and the narrowest symmetric
order-statistic interval with binomial coverage at least 95% under
independent continuous pairs. Shared-machine interference can be
correlated across pairs.

The failed development gate licenses only the frozen correction census.
Run it on the development prefix after the paired screen.

```sh
target/overlap/oracle/probe target/fixtures/wikidata.bz2 0 215 correction
```

For the historical replay, follow [the recovery note](../RECOVERY.md).
The campaign's local accounting reports child user plus system CPU
seconds for each command, along with elapsed seconds. File assembly and
the diagnostic stages ran separately from the locked timing process.
