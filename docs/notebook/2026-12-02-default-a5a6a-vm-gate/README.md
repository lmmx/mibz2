# The default A6a fast first pass against its frozen VM gate

*Claim `default-a5a6a-fast-build`, 2 December 2026. Local paired A/B on a 4-vCPU Xeon VM (2.30 GHz, AVX2, no PMU). Not i9 evidence.*

## What was tested

The preserved prototype `f451359d` was cherry-picked onto master `59065a5b` as `ff332dbb` (V1). It has four parts. `OutQ16` moves to guarded 1008/1024 chunks. A stack-resident `Slot8 { cur, end }` derives `thin[a]` lazily. A 256-record batch hoists the mark and epoch checks. `take_thick` is outlined. All of it is `#![forbid(unsafe_code)]`. The one conflict, in `construct_and_record`, was resolved by keeping master's `ideal-construction` timer and passing `injective` through.

V2 (`6908d990`, on top of V1) keeps the same first pass but changes its guard. V1 sets a `Runs::injective` flag in `src/runs.rs`, partly inside the `unsafe fn front_avx2`. V2 instead checks the pass's exact precondition on the records, in `records_injective` (`src/open.rs`): no record shares its byte with its successor unless the first has width 127, since `take_thick` merges only after a 127. `src/runs.rs` stays as on master. Both commits are on `origin/build/default-a5a6a-fast-v2`.

The frozen `stop_test` is unchanged. Clause 3 needs `wikidata` `workers-lazy` 1W and multi-worker CPU cut by at least 4%, with the 95% CI upper bound at most 0.960 on both the default and the JCC-32B build. It also needs peak RSS at most 1.020x and every guard's `ci_lo` at most 1.020. The VM has 4 vCPUs, so `mibz2-workers-lazy` at 4 threads stands in for the 8W cell. Plain `mibz2` at 4 threads runs eager `Cells` and never reaches the Open kernel.

## Registration

`registration.md` was written before each run's data. Run 1 (11 rounds, all 7 corpora, default build, four arms) is the guard sweep. Run 2 (20 rounds, Wikidata only, default and JCC-32B) was registered after run 1 and before its own data. The clause-3 verdict pools every Wikidata `mibz2-workers-lazy` pair from runs 1 and 2, per build and thread count. It uses the CPU geometric-mean ratio and a 4000-resample bootstrap (seed 1). Run 3 (V2 against V1 and master, 15 rounds) is exploratory and judges nothing.

## Results

Correctness: `cargo test --release` passed every suite on V1, with 0 failures. `cargo test --release --lib open::` passed 52/52 on V2, including the new `records_injective_guards_the_slot8_pass`. Every arm of every run produced one output hash per corpus. `parity-sha256.jsonl` matches libbzip2's SHA-256 on 42 of 42 runs: 7 corpora × {V2 `workers-lazy`, V2 `mibz2`, V1 `workers-lazy`} × {1, 4} threads. Miri was not run here (no nightly toolchain); CI's Miri job is the record for that.

Disassembly (`hygiene.py`): `process_chunk_slot8` (all four variants), `take_thick` and `OutQMeta::push_slow` have 0 `vzeroupper` and 0 `ymm` on both builds. The `<true, true>` thin-run loop has no spill stores and no reloads of spilled values. It does make one read, `cmp 0x78(%rsp)`, of the incoming stack-passed `out` length. The original prototype built at its own base (`f451359d` on `a5b51da2`) has the same loop with the same read, so this is how the claim's "0 stack reloads" was first measured. Native builds use `ymm` by design and are not this clause's build.

Clause 3, frozen rule (pooled runs 1+2, `decision.py run1-guards.jsonl run2-decision.jsonl`):

| build | workers | n | CPU ratio [95% CI] | wall ratio [95% CI] | RSS |
|---|---:|---:|---|---|---:|
| default | 1 | 31 | 0.9161 [0.8869, 0.9440] | 0.9203 [0.8906, 0.9484] | 1.0097 |
| default | 4 | 31 | 0.9177 [0.8965, 0.9398] | 0.9532 [0.9259, 0.9818] | 1.0099 |
| JCC-32B | 1 | 20 | 0.9388 [0.8997, **0.9934**] | 0.9342 [0.8976, 0.9840] | 1.0065 |
| JCC-32B | 4 | 20 | 0.9415 [0.9058, **0.9840**] | 0.9594 [0.9182, 1.0062] | 0.9952 |

Guards (run 1, `guards.py`): every guard cell has `ci_lo` at or below 1.020. The highest is `text` `workers-lazy` at 1 thread, wall 1.0509 [1.0005, 1.1013]. Untouched arms show the VM's noise at the same level: plain `mibz2` on `text` at 4 threads runs eager `Cells` and never reaches this code, yet its CPU reads 1.0499 [1.0122, 1.0897].

Run 3, exploratory (15 rounds against master): V1 CPU 0.933 / 0.933 at 1W (default / JCC-32B) and 0.934 / 0.925 at 4W. V2 CPU 0.928 / 0.894 at 1W and 0.932 / 0.940 at 4W. V2 against V1 is 0.995, 0.958, 0.998 and 1.016, and every interval but one includes 1. The records check costs nothing measurable.

## Verdict

**STOP under the frozen clause 3.** The default build passes both cells. The JCC-32B build cuts Wikidata CPU by about 6% at 1 and 4 workers, but its CI upper bounds of 0.9934 and 0.9840 exceed the 0.960 bar. Clauses 1 and 2 pass as far as this machine can check them.

The gain itself is real and consistent. Across three runs and both builds, every Wikidata `workers-lazy` CPU interval lies below 1.0, the point estimates range from −6% to −9%, and memory is flat. What failed is a 4%-with-margin bar on a noisy 4-vCPU VM under JCC alignment. Adopting under the ordinary `PERFORMANCE-POLICY.md` §2 route (CI paired bench: a primary gain beyond noise, no primary loss) instead of this claim's frozen bar would change a frozen verdict. That is the owner's decision, recorded in the claim's `needs_louis`.

## Reproduction

```bash
python3 bench/wikidata.py build bench/wikidata.json windows/wikidata-20261019 target/release/examples/windows corpora/wikidata.bz2
target/release/examples/ab gen CORP            # the six guard corpora
# base = master 59065a5b; cand = ff332dbb (V1); v2 = 6908d990; JCC builds add
# RUSTFLAGS='-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp'
ab run run2.jsonl --arms mibz2-workers-lazy@BASE,mibz2-workers-lazy,mibz2-workers-lazy@BASE_JCC,mibz2-workers-lazy@CAND_JCC \
   --threads 1,4 --rounds 20 --settle 1 --max-busy 3 corpora/wikidata.bz2
python3 decision.py run1-guards.jsonl run2-decision.jsonl
```
