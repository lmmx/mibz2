# Replaying the control

From the repository root at the P0a commit, set P to
`research/composition-probes/stable-strip-positions` and W to a fresh
absolute scratch directory. Keep the branch pin in `build.py`.
Use the pinned toolchain and locked dependencies. Need git, bzip2,
lbzip2, Python 3, binutils, and Valgrind 3.24.0 for simulation.
The corpus check needs the locally fetched bench-data history.

```sh
git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows/wikidata-20261019 | tar -xC "$W"
cargo build --release --locked --example windows --example cut --target-dir "$W/build/tools"
python3 bench/wikidata.py build bench/wikidata.json "$W/windows/wikidata-20261019" "$W/build/tools/release/examples/windows" "$W/wiki.bz2"
bzip2 -dc "$W/wiki.bz2" > "$W/wiki.raw"
for e in raw bz2; do
    cat "$W/wiki.$e" "$W/wiki.$e" "$W/wiki.$e" "$W/wiki.$e" > "$W/x4.$e"
done

for M in census fallback; do python3 "$P/build.py" "$W" stock "$M" D; done
all=18446744073709551615
STRIP_TRACE="$W/stock.trace" "$W/bin/stock-census-D" visit "$W/wiki.bz2" "$W/wiki.raw" 0 "$all" > "$W/stock.tsv"
cmp "$W/stock.tsv" "$P/results/stock.tsv"
"$W/bin/stock-fallback-D" visit "$W/wiki.bz2" "$W/wiki.raw" 0 "$all"
for L in D J; do
    for M in sim whole; do python3 "$P/build.py" "$W" stock "$M" "$L"; done
    for c in wiki x4; do "$W/bin/stock-whole-$L" whole "$W/$c.bz2" "$W/$c.raw" 10; done
    bash "$P/simulate.sh" "$W" stock "$L" 217
done
python3 "$P/profile.py" "$W" stock 217 117 "$W/P0"
```

Expected SHA-256 digests follow. Absolute paths, allocator alignment
and process IDs can change individual binary or raw simulator digests.
Use the census and disassembly, not a binary hash alone, to confirm
the route. The [handoff archive](archive/README.md) preserves the original raw simulations.

| file | SHA-256 |
|---|---|
| wiki.bz2 | 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 |
| wiki.raw | 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf |
| x4.bz2 | 0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e |
| x4.raw | 02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf |

The front trace is a concatenation of little-endian u32 arrays
`n,m,mark,ns,thin[256],thick[256],rows[256],strip[3*ns]` for all
direct attempts in ascending block order. The census writer appends.
Use an absent path for each invocation.

## First comparison

```sh
bash "$P/distinct.sh" "$W"
for L in D J; do
    python3 -B "$P/build.py" "$W" w1 sim "$L"
    "$W/bin/w1-sim-$L" visit "$W/wiki.bz2" "$W/wiki.raw" 0 217
    bash "$P/simulate.sh" "$W" w1 "$L" 217
done
python3 -B "$P/profile.py" "$W" w1 217 117 "$W/W1"
python3 -B "$P/score.py" "$W/W1"
for arm in stock w1; do
    for L in D J; do
        python3 -B "$P/build.py" "$W" "$arm" worker "$L"
        for split in train held distinct; do
            bash "$P/worker.sh" "$W" "$arm" "$L" "$split"
        done
    done
done
python3 -B "$P/score.py" "$W/W1" --work "$W" --arm w1
```

The worker export puts boundaries only on plan and finish. Its held
slice scans past blocks 0 to 216 and skips their plans and finishes.
The first held byte comes from the independent P0 stock count. Each
slice starts with a new worker, so neither the prefix nor previous
runs warm the held buffers. The original decision still counts every
file block. The separate h06 oracle log is in [distinct.txt](results/distinct.txt).

## Exact fault differential

```sh
python3 -B "$P/faults.py" "$W" make
for L in D J; do
    for arm in stock w1; do
        python3 -B "$P/faults.py" "$W" build "$arm" "$L"
        python3 -B "$P/faults.py" "$W" check "$arm" "$L" "$W/$arm-check"
    done
done
```

Use each arm's whole export after the whole build. Cases file SHA-256
`0268dc3576dc5f4705e0974eb486be6a1082e7287942b694f6605e0db49f6784`.
The first attempt to prepare the corpus found that #312 has only 54
bytes, below the intended large-block cut. Kept it as a tiny control
and also took #313. No decoder comparison had run. Eleven valid
streams, each alone and paired, then 16 perturbations with nine seeds
per stream, for 1,606 cases total. Mutations can be legal. Each
successful response is compared as **all** its bytes to the
compressed control record. An error compares the complete Debug
representation including kind, block and bit. The published hashes
summarise the evidence after the comparisons. Do not publish input
or output buffers. Each set is regenerated from the two pinned
streams plus deterministic generated cases.

## W1 additional checks

```sh
all=18446744073709551615
"$W/bin/stock-census-D" visit "$W/h06.bz2" "$W/h06.raw" 0 "$all" > "$W/distinct.tsv"
for L in D J; do
    for mode in census whole; do python3 -B "$P/build.py" "$W" w1 "$mode" "$L"; done
    for c in wiki h06; do
        "$W/bin/w1-census-$L" visit "$W/$c.bz2" "$W/$c.raw" 0 "$all" > "$W/w1-$L-$c.tsv"
    done
    cmp "$P/results/stock.tsv" "$W/w1-$L-wiki.tsv"
    cmp "$W/distinct.tsv" "$W/w1-$L-h06.tsv"
    for c in wiki h06 x4; do "$W/bin/w1-whole-$L" whole "$W/$c.bz2" "$W/$c.raw" 10; done
    "$W/bin/stock-whole-$L" whole "$W/h06.bz2" "$W/h06.raw" 10
    (unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_TARGET_DIR
     if test "$L" = J; then
       export RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
     fi
     cd "$W/src/w1-whole-$L"
     cargo test --locked --release --lib --target-dir "$W/build/w1-whole-$L")
    python3 -B "$P/properties.py" "$W" w1 "$L"
done
```

The faults runner expects the whole exports to exist. Build each
mode once in a fresh directory, regardless of the order of reading
these instructions.

Collect original and candidate library signals in both layouts, in
the same environment as above. In this container there were five
allowed CPUs but a quota of four. To reproduce the control failure
and the separate affinity check, from each whole export run

```sh
cargo test --locked --release --lib parallel::plan_tests::the_policy_here -- --exact
taskset -c 0-3 cargo test --locked --release --lib parallel::plan_tests::the_policy_here -- --exact
MIBZ2_X4_CORPUS="$W/x4.bz2" MIBZ2_X4_EXPECT_PROGRAMS=932 cargo test --locked --release --lib \
  parallel::plan_tests::wikidata_x4_programs_accepted -- --ignored --exact --nocapture
```

After the worker profiles, from the checkout run

```sh
for arm in stock w1; do
    for L in D J; do
        name=$arm-whole-$L
        objdump -d -C "$W/bin/$name" > "$W/$name.asm"
    done
done
python3 -B "$P/wire_audit.py" "$W" "$W/w1-check"
```

## E7 and P4

Use the same stock observations, faults and two layouts as W1.
Work from the project root with P and W as above. The extra path
records come from the census export only.

```sh
for L in D J; do
    for M in census sim worker whole; do
        python3 -B "$P/build.py" "$W" e7 "$M" "$L"
    done
    for src in wiki h06; do
        stem="$W/e7-$L-$src"
        "$W/bin/e7-census-$L" visit "$W/$src.bz2" "$W/$src.raw" 0 18446744073709551615 > "$stem.tsv" 2> "$stem.path"
    done
    python3 -B "$P/properties.py" "$W" e7 "$L"
    for src in wiki x4 h06; do
        "$W/bin/e7-whole-$L" whole "$W/$src.bz2" "$W/$src.raw" 10
    done
    python3 -B "$P/faults.py" "$W" build e7 "$L"
    python3 -B "$P/faults.py" "$W" check e7 "$L" "$W/e7-check"
done
python3 -B "$P/e7_results.py" "$W" census --out "$W/e7-check"
for L in D J; do bash "$P/simulate.sh" "$W" e7 "$L" 217; done
python3 -B "$P/e7_results.py" "$W" training --out "$W/e7-check"
for split in train held distinct; do
    for L in D J; do bash "$P/worker.sh" "$W" e7 "$L" "$split"; done
done
python3 -B "$P/e7_results.py" "$W" workers --out "$W/e7-check"
python3 -B "$P/p4.py" "$W" "$W/e7-check"
```

Run the corresponding library and ×4 assertions in each whole
export with the same flags and four-CPU affinity used above.

## Z3

Repeat the E7 commands replacing arm names and directories with
`z3`, except for the result readers which take different arguments.
At the same three boundaries use

```sh
python3 -B "$P/z3_results.py" "$W" "$W/z3-check" census
python3 -B "$P/z3_results.py" "$W" "$W/z3-check" training
python3 -B "$P/z3_audit.py" "$W" "$W/z3-check"
python3 -B "$P/z3_results.py" "$W" "$W/z3-check" workers
python3 -B "$P/z3_bm8.py" "$W" "$W/z3-check"
```

The last script uses the checked-in P0/Z3 elimination totals and
requires disassembly of both worker and simulation binaries.

## P9

Independent check on the new upstream pin recorded in `build.py`.
Use the same census, simulation and whole procedures as above.

```sh
for L in D J; do
    for M in census sim whole; do python3 -B "$P/build.py" "$W" r4027 "$M" "$L"; done
    for src in wiki h06; do
        stem="$W/r4027-$L-$src"
        "$W/bin/r4027-census-$L" visit "$W/$src.bz2" "$W/$src.raw" 0 18446744073709551615 > "$stem.tsv" 2> "$stem.path"
    done
    for src in wiki x4 h06; do
        "$W/bin/r4027-whole-$L" whole "$W/$src.bz2" "$W/$src.raw" 10 > "$W/r4027-$L-$src.whole" 2>&1
    done
    bash "$P/simulate.sh" "$W" r4027 "$L" 217
done
python3 -B "$P/profile.py" "$W" r4027 217 117 "$W/p9-check"
python3 -B "$P/score.py" "$W/p9-check"
python3 -B "$P/p9.py" "$W" "$W/p9-check"
```

## H10 and P10

Same build, simulation, worker, property, whole, faults and library
steps as E7 with `h10`. The strict diagnostic `h10 census` will hit
the retained AA range cover assertion in block 1 in each layout.
Keep the failure. Build the separate observer with
`python3 -B "$P/build.py" "$W" h10aa census "$L"`. Apply the E7
whole-file census commands to this observer, with both the input
binary and the output stem named `h10aa`. The worker and simulation
binaries remain `h10` throughout. At the corresponding boundaries run

```sh
python3 -B "$P/h10_results.py" "$W" "$W/h10-check" census
python3 -B "$P/h10_results.py" "$W" "$W/h10-check" training
python3 -B "$P/h10_results.py" "$W" "$W/h10-check" workers
python3 -B "$P/p10.py" "$W" "$W/p10-check"
```

The branch readers assume the recorded disassembly. Inspect any
changed symbol offset before using the PC partitions.

## Incremental ordered prefix queries

Use the same immutable input files, base, W1 and stock worker runs,
fault corpus and control binaries as above. Run one arm at a time in
a clean directory tree for each new export. Results in this repository
used `arm=q3` and `arm=b4`. The x-suffix image adds a **dense**
pre-edit oracle and double execution for exact testing. It cannot
enter a paid profile. Unset STRIP_TRACE before launching the census.

```sh
unset STRIP_TRACE
all=18446744073709551615
result="$W/new-$arm"
mkdir "$result"
for L in D J; do
    for M in census whole sim worker; do
        python3 -B "$P/build.py" "$W" "$arm" "$M" "$L"
    done
    python3 -B "$P/build.py" "$W" "${arm}x" census "$L"
    for a in "$arm" "${arm}x"; do
        for c in wiki h06; do
            log="$W/$a-$L-$c"
            "$W/bin/$a-census-$L" visit "$W/$c.bz2" "$W/$c.raw" 0 "$all" >"$log.tsv" 2>"$log.path"
        done
    done
    for c in wiki x4 h06; do
        "$W/bin/$arm-whole-$L" whole "$W/$c.bz2" "$W/$c.raw" 10
    done
    python3 -B "$P/faults.py" "$W" build "$arm" "$L"
    python3 -B "$P/faults.py" "$W" check "$arm" "$L" "$result"
    python3 -B "$P/properties.py" "$W" "$arm" "$L"
    bash "$P/simulate.sh" "$W" "$arm" "$L" 217
    for split in train held distinct; do
        bash "$P/worker.sh" "$W" "$arm" "$L" "$split"
    done
done
python3 -B "$P/profile.py" "$W" "$arm" 217 117 "$result"
for phase in proof training workers; do
    python3 -B "$P/rank_results.py" "$W" "$arm" "$phase" "$result"
done
```

Also run the complete library and ignored ×4 acceptance check
in each separate whole export as above with the matching flags.
The two score directories are alternate denominators on the same
events. Training compares to the committed P0/W1 boundaries. Each
worker comparison parses both binaries' logs from the same tree.

For `s10`, use the same four ordinary exports and commands as Q3
with `arm=s10`. The additional `s10x census` checks a second whole
construction as well as the old edit. Its per-block `seal` lines
are checked alongside `query` lines by the same result reader. The
independent property arm also runs the window and collision tests
in [s10_tests.rs](s10_tests.rs). P17 reuses the already acquired
stage and worker listings as described in [P17](P17.md).

At S10 the original generated comparison fails in both layouts on a
tiny reused arena. Preserve the test output as `$W/s10-prop-$L.log`.
Run `python3 -B "$P/seal_failure.py" "$W" "$result"` and the
additional `python3 -B "$P/properties.py" "$W" s10h "$L"` for
the matched-length check. The armed source, simulator and worker
are still `s10`. At the recorded addresses run
`python3 -B "$P/s10_scan.py" "$W" "$result"` on the paid profiles.
Save the two s10h logs as `$W/s10h-prop-$L.log` with stderr and
stdout combined, then run
`python3 -B "$P/seal_lengths.py" "$W" "$result"` to match the old
reference fingerprints and check the warm vs cold explanation.

## Local builders

Use the Round 3 loop with `arm=l14` then `arm=l17`. The same
census, proof, training and worker entry points apply. The worker
and outlined comparisons now use Q3 and stock. Explicitly check
zero entries at the old builder on the training captures. Correct
the bulk copy on every containing score. The proof builds apply
[local_check.rs](local_check.rs) before elimination on all new
paths and the same Q3 shadow before editing. Compare dictionaries
and both list orders to the old method in the matched synthetic
tests. After both sets of listings are available run

    python3 -B "$P/local_audit.py" "$W" "$arm" "$result"

for the branch sites, dynamic instruction categories and relative
assembly comparison with Q3. These commands consume saved counts
only. Do not retrace to obtain an alternate layout.

## Raw positions

For F01 and F03 use `arm=f01` and `arm=f03`, respectively, with
the incremental prefix loop above through `profile.py`. Replace
the final rank reader loop with the following, including the
additional census. Q3 profiles and worker logs are the control.
The tests inject the prior full builder and Q3 plus the dense
original pre-edit query in a separate export. Counter lines are
`projection` (before seal), `resolved` (pre-edit lists) and
`query` (after both references). Every new result comparison
uses only its single corresponding simulator profile.

```sh
for phase in census proof training workers; do
    python3 -B "$P/positions_results.py" "$W" "$arm" "$phase" "$result"
done
python3 -B "$P/local_audit.py" "$W" "$arm" "$result"
```

Run the whole builds' library and ×4 checks as in Round 3. The
additional limits and cold-reuse tests are in `properties.py`.
A raw control with the original header contents is not required.
On each control use the same initialized length that the actual
kernel saw, then poison the unused edge storage before use.

## Empty operands

Run `arm=x72` and `arm=c71` using the same builds and
simulation boundaries as F03. For the separate proofs build
`x72x` and `c71x` in census mode. Save the ordinary visit's
stdout as before and capture stderr in the corresponding
`.path`. The intermediate counts, literal partition and
Band capacities can change. The result reader checks the
original geometry, tape, edits and all outputs in [gaps.md](gaps.md).
Retain both control traces F03 and stock. The new comparison
uses no REP adjustment against F03. Apply the same correction
as in Round 6 only against stock.

```sh
for phase in census proof training workers; do
    python3 -B "$P/gaps_results.py" "$W" "$arm" "$phase" "$result"
done
python3 -B "$P/local_audit.py" "$W" "$arm" "$result"
python3 -B "$P/p56.py" "$arm" "$result"
```

The standalone inner-geometry tests also live in the
`properties.py` suite. Use the same Rust pin and task mask
for the unspecialized whole library/acceptance checks.
