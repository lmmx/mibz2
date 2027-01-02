# Reproduce the worker investigation

## Offline audit

Run from the root of this branch with Python 3.12 and assertions
enabled. No checkout of benchmark corpora, compiler, external Python
packages, network, git credentials or i9 launcher is needed.

```bash
set -euo pipefail
P="$PWD/research/composition-probes/worker-return-cost"
python3 "$P/audit.py" | diff -u "$P/data/audit-final.txt" -
```

This checks the archived inputs, distinct block digests, lengths,
D/J graph identities and coverage, the public result ledger, two release
test logs, two extra whole-output checks, and recorded code fingerprints.
It sums the Callgrind self events against the `totals` lines and rebuilds
12 TSVs from traces, graphs and prices in temporary storage. The raw
Callgrind `desc` headers specify the explicit simulated caches, even
where the startup log warns about the auto-detected L3. The archived
`audit.txt` and `audit-verification.txt` are earlier checkpoints.
`time1.json` and `time1.log.gz` are a preflight trace during a build,
excluded from the interleaved series.

[Inputs](data/inputs.tsv) are headerless with name, compressed SHA-256,
output bytes and decoded SHA-256. [Hashes](data/hashes.txt) are the
harness's short output hashes. [Primary sizes](data/sizes.txt) are the
block number and decoded length from #4219, cross-checked independently.
Parse other TSVs with CSV quoting and a tab delimiter. All diagnostic
timing tables use ms. The child JSON uses seconds. Trace fields are
thread name, monotonic ns, thread CPU ns, event and argument.

## Regenerate in a disposable checkout

The following commands describe replication, outside the closed
investigation. They write to the copy's `data/`. Keep the original
record separate. Start a fresh Bash shell in a new checkout of this
evidence head. Use the same x86-64 default features and a locked Cargo
cache. The measurement VM used Linux 6.18.64, KVM Xeon Platinum 8573C,
AVX2, BMI2, LZCNT, POPCNT, CPUs 0–4, CPU quota 400000/100000, Python
3.12.14, Valgrind 3.24.0, GNU binutils 2.44, lbzip2 2.5, bzip2 and Rust
1.99.1 (58cf8f9c3, LLVM 23.1.1). Leave several GiB for decoded fixtures,
temporary output and build products. The compiler's binary hashes also
depend on absolute paths and debug metadata.

| Pin | Purpose |
|---|---|
| `139e39d32f452fc86df4fcc0b93f2b9b2301da32` | v0.5.42 and py-0.5.42 peeled release tags, all builds |
| `c704e5516f9b485b4f3928c1dadb29c3cc532de8` | Research base, benchmark manifest and tools |
| `ae624fb3ad73ca9dfc66682666c5d11e0cdaad57` | Prior census, cases and disassembly normalization in #4219 |
| `21f17ee6f953542e4b5af5fb3642739f47c90245` | bench-data, primary windows and independent h06 prefix |
| `91401e83caeff46eb3c7bc073caee7bc6b1c5434` | evidence, release calibration and both final stock archives |

```bash
set -euo pipefail
P="$PWD/research/composition-probes/worker-return-cost"
W=$(mktemp -d)
J='-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp'
unset CARGO_TARGET_DIR CARGO_ENCODED_RUSTFLAGS AB_READ_BUF
export CARGO_NET_OFFLINE=true
cp -a "$P/data" "$W/reference"
git fetch origin tag v0.5.42 tag py-0.5.42
git fetch origin bench-data evidence
for tag in v0.5.42 py-0.5.42; do
    test "$(git rev-parse "$tag^{commit}")" = 139e39d32f452fc86df4fcc0b93f2b9b2301da32
done
git cat-file -e 21f17ee6f953542e4b5af5fb3642739f47c90245^{commit}
git cat-file -e 91401e83caeff46eb3c7bc073caee7bc6b1c5434^{commit}
python3 "$P/physical.py"
for f in stock.tsv roles.tsv lent.json; do
    cmp "$P/data/$f" "$W/reference/$f"
done
```

[physical.py](physical.py) reads pinned Git objects. It neither launches
a workstation run nor changes a ready tag. A shallow checkout needs
the named objects. The first two refs are the release tags and
the other historical objects can be fetched by their exact hashes.

### Release exports and fixtures

```bash
python3 "$P/export.py" "$W/base" base
python3 "$P/export.py" "$W/timed" timeline
(
    cd "$W/base"
    RUSTFLAGS= cargo +1.99.1 build --locked --release --example ab --example windows
    RUSTFLAGS="$J" cargo +1.99.1 build --locked --release --example ab --target-dir "$W/J"
)
if ! test -f corpora/wikidata.bz2; then
    mkdir -p corpora
    git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows/wikidata-20261019 |
        tar -xf - -C "$W"
    python3 bench/wikidata.py build bench/wikidata.json "$W/windows/wikidata-20261019" \
        "$W/base/target/release/examples/windows" corpora/wikidata.bz2
fi
python3 "$P/corpora.py" "$W/corpus" >"$W/inputs.tsv"
cmp "$W/inputs.tsv" "$P/data/inputs.tsv"
python3 "$P/lengths.py" "$W/corpus"
cmp "$W/reference/lengths.tsv" "$P/data/lengths.tsv"
```

[export.py](export.py) uses `git archive` on the release pin for
Cargo.toml, Cargo.lock, rust-toolchain.toml, README.md, examples, benches,
tests and src. It injects only into new directories. [lengths.py](lengths.py)
reframes each candidate block at its true bit offset with its own CRC,
decodes it with libbzip2, then verifies the concatenated hash and length.
This is offline fixture verification, outside the decoder.

### Stock counters and diagnostic timing

```bash
bash "$P/profile.sh" "$W/base/target/release/examples/ab" "$W/corpus" "$W/profile" D
bash "$P/profile.sh" "$W/J/release/examples/ab" "$W/corpus" "$W/profile" J
for f in "$W/profile"/*; do
    gzip -nc "$f" >"$P/data/profiles/$(basename "$f").gz"
done
python3 "$P/counters.py" "$W/profile" >"$P/data/counters.tsv"
(
    cd "$W/timed"
    RUSTFLAGS= cargo +1.99.1 build --locked --release --features trace \
        --example ab --target-dir "$W/timeD"
    RUSTFLAGS="$J" cargo +1.99.1 build --locked --release --features trace \
        --example ab --target-dir "$W/timeJ"
)
python3 "$P/collect.py" "$W"
mv "$P/data/traces" "$W/old-traces"
cp -a "$W/traces" "$P/data/traces"
python3 "$P/timing.py"
```

[collect.py](collect.py) alternates stock and diagnostic order, flips
layout order each round, checks every output and saves raw calls. Both
use the file-backed `child mibz2 10` arm. No taskset for timing. Expect
scheduling, counter and cache variation. The VM series is diagnostic.

### Verification and replay

```bash
bash "$P/build.sh" "$W/check" control sweep
python3 "$P/verify.py" "$W/check" sweep | tee "$P/data/verify.log.txt"
cmp "$W/reference/sweep-exact.tsv" "$P/data/sweep-exact.tsv"
python3 "$P/distinct.py" "$W/corpus"
cmp "$W/reference/distinct.tsv" "$P/data/distinct.tsv"
python3 "$P/codegen.py" "$W" >"$P/data/code.tsv"
for layout in D J; do
    flags=
    if test "$layout" = J; then flags=$J; fi
    (
        cd "$W/check/sweep"
        export RUSTFLAGS="$flags" MIBZ2_X4_CORPUS="$W/corpus/wikidata-x4.bz2"
        args=(--release --locked --target-dir "$W/check/sweep-$layout")
        taskset -c 0-3 cargo +1.99.1 test "${args[@]}" --lib --test read_api \
            --test reader_panic -- --test-threads 3 >"$P/data/tests-$layout.txt" 2>&1
        taskset -c 0-3 cargo +1.99.1 test "${args[@]}" --lib wikidata_x4_programs_accepted \
            -- --ignored --nocapture >"$P/data/programs-$layout.txt" 2>&1
    )
done
python3 "$P/model.py"
python3 "$P/bounds.py"
python3 "$P/critical.py"
python3 "$P/audit.py"
```

Test affinity matches the four-CPU quota. On other hosts select four
permitted CPUs. The archived whole-output checks invoked the built
test executables directly. [codegen.py](codegen.py) hashes disassembled
function bodies after removing nop padding, RIP offsets and symbolic
branch addresses. Missing symbols remain explicit. [verify.py](verify.py)
compares bytes and error objects through the public reader. Scheduling
can affect which speculative graphs finish after an earlier error.
The successful full-corpus graphs and public output/error ledger are
the comparison points.

### Order and limits

The scope and gate were pinned at `8c3097dd3`, the phase measurements
and design at `d63780919`, and the initial checker at `219218abd`.
[SWEEP.md](SWEEP.md) records the preflight settlement repair made before
the public corpus pass. `585c35c6e` records the stop and original price.
`cf19742b1` adds block-size accounting and verification, and `aad20c433`
checks the terminal constraints on each recorded call. Subsequent
verification does not change the price or decision. The independent
review and the two original diagnostics are preserved. This branch
contains neither a paid candidate nor an adoption registration.
