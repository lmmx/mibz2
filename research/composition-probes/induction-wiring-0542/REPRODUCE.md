# Reproduce the 0.5.42 experiment

The branch descends from the published tag. All decoder edits are in
[IW.patch](IW.patch), applied in scratch trees by [build.sh](build.sh).
The project reserves production paths separately. Applying this patch from
the tag root with `git apply` gives the full candidate. The branch contains
no production or workstation queue change.

To verify provenance separately, download the crates.io archive for
`mibz2` 0.5.42 and compare to the Git checkout at the base pin.

```bash
d=$(mktemp -d)
curl -fLsS https://static.crates.io/crates/mibz2/mibz2-0.5.42.crate -o "$d/release.crate"
echo "cd9467045cb160509d0adcab2953367715be9bd65d70047c9ddf107520d053fc  $d/release.crate" | sha256sum -c -
tar -xzf "$d/release.crate" -C "$d"
cat "$d/mibz2-0.5.42/.cargo_vcs_info.json"
diff -qr src "$d/mibz2-0.5.42/src"
```

The baseline archive is pinned in build.sh. Use Linux x86-64 with AVX2,
PCLMUL, CPUs 1–4 available, binutils, Python 3.12, bzip2, lbzip2,
Valgrind 3.24, and the repository's Rust 1.99.1. D takes the defaults.
J adds the two LLVM flags in build.sh to both rustc invocations, as in the
current cooperative recipes. Both link the release's own recalibration driver
with fat LTO, one codegen unit, line tables and opt level 3. No native CPU
flag. Only the driver is given `--cfg recal_machine`, to accept the optional
core count. The decoder uses the published defaults. Build paths can change
the binary hashes and placement. [audit.json](audit.json) gives the measured
hashes, layouts, machine and inputs. The uninstrumented tree hashes cover
all files in src in sorted relative path order (the D tree for each source). J's boundary-test edits are
applied **after** building the driver.

Start from this branch in a disposable checkout. Use a fresh output directory
for the scripts, as the paired screens open their raw logs exclusively. The
commands below keep the tracked results intact.

```bash
set -euo pipefail
root=$PWD
p=research/composition-probes/induction-wiring-0542
w=$(mktemp -d)
git fetch --no-tags origin bench-data:refs/remotes/origin/bench-data
git rev-parse --verify '21f17ee6f953542e4b5af5fb3642739f47c90245^{commit}'
git rev-parse --verify '139e39d32f452fc86df4fcc0b93f2b9b2301da32^{commit}'
cargo fetch --locked
cargo build --locked --offline --release --example windows
python3 "$p/inputs.py" "$w/data"
mkdir "$w/logs"
# build.sh uses the checkout root to archive only the pinned release.
for a in base IW; do
  for l in D J; do
    (cd "$p" && bash build.sh "$w" "$a" "$l")
    (cd "$p" && CLOCKS=1 bash build.sh "$w/clock" "$a" "$l")
  done
done
(cd "$p" && bash build.sh "$w" count D)
cp "$p"/*.py "$p"/check.rs "$p"/profile.sh "$w/logs"
# audit.py locates bench/ relative to its source file, run it in place below.
(
  cd "$w/logs"
  for a in base IW; do
    for l in D J; do
      bash profile.sh "$w" "$a" "$l" wiki "$w/data/wiki.bz2" 209700196
      bash profile.sh "$w" "$a" "$l" h06 "$w/data/h06.bz2" 122400000
    done
  done
  "$w/count-D/driver" "$w/data/wiki.bz2" whole 4 1 209700196 4 2>wiki.counts
  "$w/count-D/driver" "$w/data/h06.bz2" whole 4 1 122400000 4 2>h06.counts
  python3 summarize_census.py wiki.counts h06.counts
  python3 prices.py >prices.tsv
  python3 sites.py >sites.tsv
  python3 parity.py "$w" IW >parity.log
)
(cd "$p" && python3 audit.py "$w" >"$w/logs/audit.json")
(
  cd "$w/IW-D"
  CARGO_BUILD_JOBS=2 taskset -c 1-4 cargo test --locked --offline --lib --test decode \
    --test read_api --test corpus --test kernels --test in_place --test reader_panic \
    --no-fail-fast -- --test-threads=2
)
(
  cd "$w/IW-J"
  python3 "$root/$p/boundary.py"
  RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
    CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib \
    -- open:: --test-threads=2 --nocapture
)
cd "$w/logs"
python3 screen.py "$w" IW
python3 report.py IW >wall.tsv
python3 stage_wall.py "$w" >stage.tsv
```

The original inputs were prepared with the same `examples/windows` executable
in two invocations, one for each dated dump. The h06 bytes follow the
strip-constructor-lb64-i9 recipe. Only complete blocks are kept, verified by
the release's windows example and by the pinned digests. No compressed or
decoded corpus is added to the repository. The timing order and excluded
warmup are explicit in screen.py. Measured calls consume and check every
whole output after the clock. Reader timings use the release's lent-buffer
drain. RSS includes startup and verification.
Each reader process checks the hash in a separate decode before both calls.
Each timed drain checks the delivered length. See parity.py
and check.rs for the separate byte-for-byte comparisons and failed prefixes.

## Reading the evidence

* Each profile TSV starts with stage and helper totals. Then come instruction
  sites, Intel syntax, including only sites with >=10,000 dynamic instructions.
  The address map uses the release's `attribute.py` and `stages.py`. A symbol's
  inlined helpers can receive separate rows. Compare the whole stage, not a
  single Rust function's subtotal. Scheduling and aliasing in the simulator can
  move branch predictions. The stack counts in prices.py include helpers between
  the first and last reported BM8 sites. They are a proxy for spills and reloads.
* Census records are emitted at different points on different threads, in no
  fixed order. Never pair E and S by line number. E0 is a flattened 3 by 4
  table of width relation (less, equal, greater) and empty-operand mask (none,
  x, y, both). E1 is previous relation (including a final row for start) by
  current relation. E2 counts summed encoded copy lengths, long joins, any
  empty, self, adjacent, unchanged recipient and both empty. S0 gives rows,
  strips, initial nodes, removed mass, steps and metadata-enabled flag. S1
  gives the eight span bins defined in census.py, retained rows and literals.
* errors.tsv contains case, API, delivered length, debug result and SHA256 of
  delivered bytes. The raw comparison includes the bytes. Baseline and IW
  are compared separately in each layout. The screen's driver hashes are the
  ledger's FNV word hash, independent of these checks.
* IW.jsonl holds one child per row with both calls, peak RSS in KiB, process
  user/system CPU, minor faults and involuntary context switches. Reported
  ratios use the second call within each pair. Bootstrap intervals are
  descriptive, especially for small cells. clocks.jsonl is a different build.
  Its vectors give worker ns for arena, elimination with bottom assignment,
  seal, wire, followed by the four counts. Only successful constructor exits
  contribute the first three times. This breakdown differs from the source
  line attribution of the i9 account.

## Local validation and CPU visibility

Run `python3 verify.py` in the tracked probe directory for an offline check
of the patch digest, layouts, parity records, timing plan, call hashes and
recomputed tables. It does not need the corpus or a decoder build.

[tests.log](tests.log) contains selected original test lines. The initial D
run used the command above without taskset. On this VM the process sees five
cores but has a four-CPU quota. The library test
`parallel::plan_tests::the_policy_here` failed with “5 cores of 4 CPUs”.
Repeat the following in each of base-D and IW-D to see the difference.
The baseline reproduction used `CARGO_PROFILE_TEST_OPT_LEVEL=0` and
`CARGO_PROFILE_TEST_DEBUG=0` to save compile time. IW-D used the release
repository's default test profile. No source changes to the test or policy.

```bash
cargo test --offline --locked --lib parallel::plan_tests::the_policy_here -- --exact
taskset -c 1-4 cargo test --offline --locked --lib parallel::plan_tests::the_policy_here -- --exact
```

The names containing `miri` in the log are ordinary Rust tests in this run.
No Miri or independent B5 review is claimed.
