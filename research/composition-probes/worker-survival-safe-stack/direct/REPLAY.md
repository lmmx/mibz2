# Replaying the return-word experiment

Run on Linux x86-64 from a clean checkout containing this directory. Use
the pinned Rust 1.99.1, Python 3.12, Cargo's locked dependencies, GNU
tar, bzip2, taskset, git and flock. The offline option assumes the
dependencies are already cached. This worktree supplies the research
overlay only. Builders reconstruct their own pinned decoder under
`target/`. No production edit or cooperative queue entry is needed.

## Verify archived ledgers

From the repository root, the byte, coverage and timing summaries can
also be checked without rebuilding or downloading any data.

```bash
D=research/composition-probes/worker-survival-safe-stack/direct
python3 "$D/ledgers.py" "$D/raw"
python3 "$D/validate.py" "$D/raw"
python3 "$D/score.py" "$D"/raw/{legacy-jcc,dev,direct,jcc}.tsv
```

## Inputs

```bash
export CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=1 RUSTUP_AUTO_INSTALL=0
P=research/composition-probes/worker-survival-safe-stack
D=$P/direct
W=target/wide
R=target/replay-3499
T=target/simd-cert-2l/corpus
LOCK=/tmp/mibz2-paid.lock
mkdir -p "$R"
git fetch --no-tags origin refs/heads/bench-data:refs/remotes/origin/bench-data
git fetch --no-tags origin 67301659ea3f2f39b25122a3136ba24f2d9f2e5e
git fetch --no-tags origin 0afb91df225e825b255f84c2504c98478089ca02
bash "$D/prepare.sh"
python3 "$D/geometry.py" "$T/wikidata.bz2" "$R/geometry.tsv"
cmp "$R/geometry.tsv" "$D/raw/geometry.tsv"
```

The measured bench-data ref was `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`.
The corpus builder checks the compressed SHA against `bench/wikidata.json`.
[fixtures.py](fixtures.py) verifies the uncompressed byte pin and constructs
a first-four / last-eight window split. No result sharing between members
is used in any decode. A second run of the geometry command needs a new
output path. The old and new paid seeds are fixed.

## Historical alignment cell

```bash
taskset -c 0,1 bash "$D/legacy.sh" stage
taskset -c 0,1 bash "$D/legacy.sh" gate
taskset -c 0,1 python3 "$D/check.py" legacy >"$R/legacy-check.tsv"
cmp "$R/legacy-check.tsv" "$D/raw/legacy-check.tsv"
flock "$LOCK" taskset -c 0,1 bash "$D/legacy.sh" run "$R/legacy-jcc.tsv"
python3 "$D/score.py" "$R/legacy-jcc.tsv"
```

The original 0afb91df harness supplies the complete H+I+S library tests,
two JCC-aligned paid binaries and the seed-3499 reader benchmark. The
independent untimed verifier uses the same Cargo profiles and feature sets
as the timed stock and W libraries. It compares returned bytes across
sequential, two-worker parallel, guarded placement, placement probe and
public pool reader. It checks typed errors including the Error wrapped by
the reader, omitting the unguarded probe on invalid inputs. In the recorded
run each arm ran separately and its full verifier transcript was compared
with the other using `cmp`. See [the log](LOG.md) on valid mutations the
original verifier called errors.

### Regression checks for the repaired verification harness

Use the old library built in the gate step above. Keep the timed historical
driver at its original pin. Never use the old verification command with
the old piped runner. See [the original report](../README.md).

```bash
U=target/legacy/target/worker-survival
timeout 30 python3 "$D/harness_test.py"
rustc --edition=2021 -Copt-level=1 -Ccodegen-units=1 --cfg 'feature="with-placed"' \
  --extern mibz2="$U/build-jcc32/release/deps/libmibz2.rlib" "$P/driver.rs" -o "$W/fixed-driver"
for c in onebyte text_x8; do
  taskset -c 0,1 "$W/fixed-driver" verify "$T/$c.bz2" 2
done
```

## Current release

```bash
python3 "$D/build.py" S W A B C
python3 "$D/build.py" S W A B C --mode jcc32
python3 "$D/build.py" S W A B C --audit
CARGO_PROFILE_TEST_DEBUG=0 taskset -c 0,1,2,3 python3 "$D/build.py" A --tests
bash "$D/boundary.sh"
python3 "$D/build.py" B C --stage-tests
for a in B C; do
  taskset -c 0,1,2,3 bash "$D/worker_tests.sh" "$a"
done
python3 "$D/check.py" cases S-base W-base A-base B-base C-base >"$R/cases.tsv"
python3 "$D/check.py" exact S-base W-base A-base B-base C-base >"$R/dev-check.tsv"
python3 "$D/check.py" audit S-base-audit W-base-audit A-base-audit B-base-audit C-base-audit \
  --data train cycle-400000 cycle-435000 cycle-446000 >"$R/audit.tsv"
python3 "$D/campaign.py" dev "$R" --lock "$LOCK"
```

A compiles the full library tests with Cargo. The separate [boundary
check](boundary.sh) appends three opt-0 unit tests to a fresh instance
of the same addressed source using A's locked development dependencies. To avoid a shared Cargo
build lock, B and C use those exact development dependencies and separate
Rust library test binaries. Their focused suites cover open, placement,
whole output, pooled and in-memory readers. C adds two packing tests.
The individual test filter list and compiler flags are in
[worker_tests.sh](worker_tests.sh). Audit builds use opt 1, with logging
outside the worker benchmark. In some early logs a column for a counter
absent in that worker's code was omitted instead of showing a zero.
`open` counts walks with n ≥ 65,536. `tape` and `copy` on S/W are restricted
to m ≥ 65,536 to match the training address threshold. The address reports
give pre-RLE1 bytes, retained rows, dictionary end offset and band count.
In B/C the offset includes the 16 KiB descriptor reservation. The evacuation
reports give pre-RLE1 bytes, committed destination bytes at the cut and
tape extent. `move` reports C's copied page count and destination bytes.

## Transfer

Use the printed strongest development arm. Preserve the original choice
for the recorded transfer, even if a rerun ranks the candidates differently.
Each cell acquires the shared lock separately and uses a new output path. Keep incomplete runs
and report them as incomplete. Do not pool differing alignments.

```bash
a=$(python3 "$D/campaign.py" select "$R" | awk '{print $2}')
python3 "$D/check.py" exact S-base W-base "$a-base" --routes direct native pool \
  --data wikidata_x4 >"$R/full-check.tsv"
python3 "$D/check.py" exact S-base W-base "$a-base" --data held >"$R/held-check.tsv"
python3 "$D/check.py" exact S-jcc32 W-jcc32 "$a-jcc32" --data wikidata_x4 >"$R/jcc-check.tsv"
python3 "$D/check.py" audit "$a-base-audit" --routes direct native \
  --data wikidata_x4 >"$R/dispatch.tsv"
python3 "$D/check.py" audit S-base-audit W-base-audit --routes direct \
  --data wikidata_x4 >"$R/control-dispatch.tsv"
python3 "$D/alloc.py" S-base W-base "$a-base" >"$R/allocator.tsv"
python3 "$D/campaign.py" transfer "$R" --lock "$LOCK"
python3 "$D/score.py" "$R"/{dev,direct,held,jcc,native,pool,guards}.tsv
python3 "$D/validate.py" "$R"
```

The noninstrumented executable uses a fresh process per observation with
opt 3, fat final LTO, one codegen unit and no native tuning. The input is
resident before API timing. `direct` calls `decode_parallel` with ten
threads requested and the existing service topology override. `native`
requests ten without the override. `pool` uses a two-worker lending reader
through EOF. Its only wall measure is through consumption. Its LE64 sum
restarts the grouping at each loan, so compare it only within that route.
The normal whole-output sum covers all bytes after the Vec is returned.
CPU, RSS and faults are the full child's wait4 usage, including input
loading, consumption and teardown. All raw observations are retained.
The cgroup delta columns include other processes. The optional glibc
libmemusage diagnostic records requested heap and allocator calls from
separate executions. It has no role in time or RSS scores.
