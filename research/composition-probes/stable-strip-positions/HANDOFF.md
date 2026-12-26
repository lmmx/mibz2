# Stable strip positions · paused on 26 December 2026

**Resume here.** The owner stopped the investigation after the P75
forecast. No check was running at the stop. No subsequent build,
simulation, workstation attempt or PR action was initiated. Work is on
`research/stable-strip-positions`. The claim was
`decoder-composition--stable-strip-positions`, mechanism
`retained-strip-ordinal-elimination`. The departing session releases
its hold after verifying the push. Never reuse its session identifier.

## Best candidate

**H81** was implemented in `a03c62adbd0ab12be1d6c2187eaa624dade88f3f`.
Use the handoff branch for the subsequent shadow tests and readers.
The full worker report is at `1ffb7a404d934807e5d0effe4777b3696fe7f811`.
The [archived patch](archive/README.md) is the complete ordinary H81
source difference against the tested base
`935239c7f9eabd1a01b87fd8a29988d78bde0fb6`. The checkout itself has no
production edit. [P9](P9.md) covers the later change to master at #4027.
Reconcile any later source drift before porting. Keep the old base
for reproducing these results.

[H81](H81.md) inherits W1, Q3, F03 and X72. Stable retained positions
let us discard the AA list, project the two RLE1 searches and resolve
aligned empty gaps before elimination. H81 then installs S in L order
and carries each positive gap's right endpoint and packed predecessor
ordinal plus width in two words of the existing arena. This keeps
X72's exact contact sequence and the old elimination kernel. See
[compact_guides.py](compact_guides.py), [h81.rs](h81.rs),
[gaps.md](gaps.md) and [positions.md](positions.md).

| Evidence | D | J |
|---|---:|---:|
| Training middle saving over X72, forecast 0.90% | 1.694% | 1.826% |
| Held plan + finish saving over X72, forecast 0.36% | 0.607% | 0.379% |
| Held saving over stock, including the copy adjustment | 3.406% | 3.379% |
| Distinct c06 saving over X72 | 0.363% | 0.163% |
| Held saving over X72, issue only | 0.186% | 0.199% |
| Held saving over X72, doubled misses | 0.813% | 0.467% |

These are [software scores](screen.md). **No i9 time has been measured.**
The ×4 ten-thread paper estimate is 124.348316 ms, about 1.41 ms
under the 125.76 ms reference and still far from 83.88 ms. H81
alone saves an estimated **0.236813 ms over X72**. Stress the removed
work down 20% and added work up 20% and only **0.063841 ms** remains.
Reversing that stress gives 0.409786 ms. See [prices](results/prices8/prices.md)
and [the cumulative estimate](round9.md). The distinct J result
barely clears 0.15%. The builder alone is 48.14% / 45.35% costlier
than stock. The benefit depends on later savings. The outlined node
instruction reduction beat its forecast, but much of it disappeared
in the inlined worker. [P67](P67.md) gives the actual limits.

Both layouts checked all 431 Wikidata and 142 distinct blocks, the
three full streams at ten threads and 932 accepted Programs on ×4.
Of 368 direct blocks, 366 used the projection. Wikidata 229 and c06
21 reached the cap and correctly used the old RLE scan. All
54,264,705 links, 23,443 edit hits and 1,606 mutation responses
matched, including 75 successes and 1,531 errors. Library tests
passed 342 with seven ignored per layout, then ×4 passed separately.
See [results/H81](results/H81), [failure log index](archive/README.md)
and [raw profiles](archive/README.md). No new unsafe code was needed.

## Exact next step, unfinished

1. From fresh master run `python3 frontier/tools/frontier.py brief --rules --can shell,rust,python,git,github,long-context,repo-write,math`.
   Inspect live holds and flags and obtain a fresh investigation hold
   under the current rules before writing. Preserve the research history
   and leave the separate PR pin alone.
2. Read [P71](P71.md) through [P75](P75.md). P73 proved the two
   transition schedules on all 1,111,450 training contacts and the
   small and limit cases. P74 is a cost bound only. **P75 has just
   the frozen forecast** at `1b6409bc126af36fd818d6b247e7b82fbd43a025`.
   There is no `p75.py` or P75 result. Restore only the training source
   trace with the following commands. Use the same 217-block cutoff
   as [p73.py](p73.py), which selects 117 direct blocks.

```sh
P=research/composition-probes/stable-strip-positions
R=$(mktemp -d)
tar --zstd -xf "$P/archive/traces.tar.zst" -C "$R" stock.trace
```

3. Implement the already specified **supply proof** in `p75.py`.
   Use `p5.endpoints`, `p18.gaps`, the aligned `p53.events` and
   `p53.four` oracle, `p72.small` and the moving-guide bound.
   Issue L owner j+1 and stable F slot k+1 on the original write.
   Extra I slots start at s+1. Preserve the initial B destination
   when a C extends. Compare all links, names, rights, widths and
   recovered F03 records before the P73 transition. Check both signs,
   width 32,768, id 65,535, failed guards and guide overlap for all
   three layouts in P75. Do not pass the new representation to the
   existing unchecked kernel. No Round 10 prices or implementation
   have been selected. Keep held blocks out of this proof. Before
   building, commit at least 20 prices and freeze a gate and forecast.
   No GPU, PGO, model dispatch, stored decoder index or cloud timings.
   New or changed unsafe requires independent review.

## What failed

Nine rounds priced 322 proposals and built 19 kernels. The full
sequence, forecast misses and competing arms are in [README](README.md)
and [the delta](../../../frontier/deltas/2026-12-26-decoder-composition--stable-strip-positions.md).

- E7 spent too much per elimination. Z3, B4 and the L14/L17 replay
  removals exposed expensive common-loop code generation. H10 missed
  eligibility and AA coverage. S10 lost despite saving LONG copies.
- D04 and D02 removed both the bottom walk and Band. Neither cleared
  both held gates. F01 passed but F03 did better. C71 and K84 lost.
- V91 and V92 removed the S scan by issuing B in L order. Both were
  exact. The extra construction work cost more than the removed pass.
  Held deltas were +0.100% / +0.028% and +0.365% / +0.375% against H81.
- P70's whole stretches were almost all singletons. P72's local
  recovery spent 1.931M modeled units in branches against only 1.140M
  for the complete old bottom walk. Keep the permanent B starts from
  P71. P73 eliminates recovery by giving only positive B slots owners.
  The previously closed families in `frontier/dead-ends.tsv` and the
  ground-up journal stay closed absent fresh evidence.

## Open PR and physical gate

[#4097](https://github.com/lmmx/mibz2/pull/4097) is **W1 only**.
Its separate head `research/stable-strip-positions-i9` is pinned at
`6ce44e191b332fe85aae8896b459eb7385497588`. It compares stock with
`914aa637fe72a28643597efaae003a0ea45612e7`. The one-attempt forecast
is 0.564 ms. The ready signal was already sent once. No independent
exact-head review was present at the last observation, 12:21 UTC.
The macOS arm64 job never acquired a runner and was cancelled. The
[stored checks report](archive/ci-4097.json) validated 22 and excepted
that job and its enclosing run 51892189539. The first watcher recorded
a failure. The follow-up independent gate ends in
`--fit-ordered-j3-macos-exception`. Its readiness is not a review.
No row was queued and no i9 attempt was used here. Do not re-signal,
change, replace, close, queue or merge the PR as part of this handoff.

## Rebuild and check H81 in a future session

Run the following Bash from this branch's repository root in a fresh
scratch directory. These are reproduction commands, not additional
trials performed at handoff. Use Git, Python 3, Rust 1.99.1
(`58cf8f9c3`), locked dependencies, bzip2, lbzip2 and GNU tar.
The exact corpus commit must be available locally. If missing,
fetch `origin bench-data` with its history. The data hashes and
control details are in [replay.md](replay.md). The original four
allowed CPUs were 0–3. Set MASK to an available four-CPU set on
a different host. The build script sets the J alignment flags.

```bash
set -euo pipefail
P="$PWD/research/composition-probes/stable-strip-positions"
W=$(mktemp -d)
MASK=${MASK:-0-3}
DATA=21f17ee6f953542e4b5af5fb3642739f47c90245
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_TARGET_DIR
git archive "$DATA" windows/wikidata-20261019 | tar -xC "$W"
cargo build --release --locked --example windows --example cut --target-dir "$W/build/tools"
python3 -B bench/wikidata.py build bench/wikidata.json "$W/windows/wikidata-20261019" "$W/build/tools/release/examples/windows" "$W/wiki.bz2"
bzip2 -dc "$W/wiki.bz2" > "$W/wiki.raw"
for e in bz2 raw; do
    cat "$W/wiki.$e" "$W/wiki.$e" "$W/wiki.$e" "$W/wiki.$e" > "$W/x4.$e"
done
bash "$P/distinct.sh" "$W"
python3 -B "$P/faults.py" "$W" make
for L in D J; do
    for a in x72 x72x h81 h81x; do
        python3 -B "$P/build.py" "$W" "$a" census "$L"
        for c in wiki h06; do
            f="$W/$a-$L-$c"
            "$W/bin/$a-census-$L" visit "$W/$c.bz2" "$W/$c.raw" 0 18446744073709551615 >"$f.tsv" 2>"$f.path"
        done
    done
    for a in stock h81; do
        python3 -B "$P/build.py" "$W" "$a" whole "$L"
        python3 -B "$P/faults.py" "$W" build "$a" "$L"
        python3 -B "$P/faults.py" "$W" check "$a" "$L" "$W/results/$a"
    done
    for c in wiki x4 h06; do
        "$W/bin/h81-whole-$L" whole "$W/$c.bz2" "$W/$c.raw" 10
    done
    python3 -B "$P/properties.py" "$W" h81 "$L"
    (
        cd "$W/src/h81-whole-$L"
        if [[ "$L" == J ]]; then
            export RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
        fi
        T="$W/build/h81-whole-$L"
        taskset -c "$MASK" cargo test --release --locked --lib --target-dir "$T"
        export MIBZ2_X4_CORPUS="$W/x4.bz2" MIBZ2_X4_EXPECT_PROGRAMS=932
        taskset -c "$MASK" cargo test --release --locked --lib --target-dir "$T" parallel::plan_tests::wikidata_x4_programs_accepted -- --ignored --exact --nocapture
    )
done
for part in census proof; do
    python3 -B "$P/gaps_results.py" "$W" h81 "$part" "$W/results/h81"
done
```

The proof reader needs both X72 and X72x logs. The mutation oracle
must run stock first, separately per layout. The existing score tables
and [raw record extraction instructions](archive/README.md) allow
inspection without repeating a profile. Keep archive extraction
separate from fresh builds because several writers refuse existing
files. No new timing, production merge or release is implied.
