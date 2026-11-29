# Synthesis, thirty-fifth pass: which benches are calibrated, and a path-length difference that separates them

*29 November 2026. Recurring `synthesise` claim. Read: every commit on `master` from `9128e3cb` (`synthesise-34`, #1522) to `7ee1731b` (#1550). That is the explore on the CI stage table's null (#1538), the A3 three-symbol scanner readback and its cross-check (#1528, #1535), the 0.5.19 post-tag record and cross-check (#1519, #1537), the C6 review of #1282 (delta `2026-11-29-plan-schedule-c6-review`), and the process merges (#1341, #1482, #1541–#1550). Everything was re-read from its primary source: the workflow and recipe files at the commits named, and the stage note's table. This pass is read-only and measures nothing new.*

## 1. Three null calibrations, two outcomes

There are now three independent readings of a bench under a true null. They disagree in a way that can be traced to how each one launches its two arms.

| Null reading | Bench | Arm binaries launched as | Calibrated? |
|---|---|---|---|
| Pass 34, release-scaling 0.5.18 vs 0.5.19 (i9, `be5a0471`) | `.just/bench.just` `bench-release-scaling` | `$W/build-v0.5.18/target/release/examples/ab` against `$W/build-v0.5.19/…`, paths of **equal length** | **Yes.** 1/16 wall/CPU cells exclude 1, against 0.8 expected. |
| ci-pattern-4t A/A (#1034's flag, 2026-11-27) | CI wall table, 4T | `bin/ab` against `base/ab`, **10 against 11 bytes** | Yes, after the RSS regime and round-0 order effects were removed. |
| Stage-table null (#1538), nine strict-null CI runs | CI stage table, 1 pinned CPU | `bin/phases` against `base/phases` (`.github/workflows/bench.yml` lines 156, 200, 245), **10 against 11 bytes** | **No.** The RMS t is 4.28 (total) and 2.75 (walk), where 1.41 is expected. #1497 and #1505 built the same source and flagged in opposite directions, at t = −5.2 and +11.2. |

(The RMS t of 4.28 re-derives from the note's nine t values.)

The stage note rules out code layout, because head and base `.text` are byte-identical. It narrows the cause to something that is **fixed for one arm within a run and redrawn between runs**, and it names only page placement and order drift. There is a third candidate, documented in the practitioner literature: the process's initial stack address. Linux places `argv` and `envp` strings at the top of the stack, so the address of every stack frame shifts with their total size. Mytkowicz, Diwan, Hauswirth and Sweeney ("Producing wrong data without doing anything obviously wrong!", ASPLOS 2009) measured biases of several percent, of either sign, from environment size alone. This candidate fits every fact the note gives:

- **Fixed within a run for each arm:** the argv[0] lengths differ by one byte, and that offset is constant.
- **Redrawn between runs:** a CI runner's environment changes size from run to run (`GITHUB_RUN_ID`, `GITHUB_RUN_NUMBER`, `RUNNER_*` and the ref names all vary in length). So the one-byte arm offset falls on a different 16-byte, cache-line or 4 KiB-aliasing class on each run, and the sign of the bias is random.
- **Identical `.text` gives no protection.** The binaries are the same, but their stacks are not at the same address.
- **The walk is hit hardest** (2.06% between-run SD, against 1.20% for the total), and a spill-heavy loop is what this mechanism would hit. On the forward-lane walk, `docs/notebook/2026-11-28-walk4-spills-and-mlp-dissection.md` counts 37 stack operations per four-lane step. Store-to-load forwarding and 4 KiB aliasing between those stack slots and heap tables both depend on the stack address modulo 4096. (That census is of `#1312`'s walk, not the shipped one. The shipped walk's spill count is not measured here.)
- **The 1-CPU stage table shows it, and the multi-threaded wall table does not:** each stage's within-run SE is 0.57–0.85%, so a fixed offset of 1–2% shows up clearly. At 4T, the scheduling and RSS regimes are larger than this offset.

The one fact that weighs against it is that the CI wall table is calibrated at 5.3% of 189 cells, including its 1T cells, despite the same 10-against-11-byte paths. That is not decisive. A 1T wall decode carries more noise than a fastest-of-two stage time, and a whole decode dilutes any single loop's sensitivity. **The mechanism is a hypothesis, not a result.**

## 2. What this changes now

- **The A3 adoption PASS (#1343) is not exposed to it.** `bench/scanner_a3_k3.py` at `d978dddd` copies both arms to `tmp/base-phases` and `tmp/head-phases`, paths of equal length, in one environment. That pass's −6.2% serial-scan cut on the i9 also matches its VM prediction (fifth station-S transfer pair, pass 33). Nothing here weakens that verdict.
- **The release-scaling A/A (pass 34) is consistent with it.** Its arms have equal-length paths, and it is calibrated.
- **The rle1 build gate needs this caveat.** `rle1-2load-filter-build` judges its value on CI (text ≥ 1.5%, runs/onebyte ≥ 5%), and RLE1 is a stage (`A9`) of the stage table. Its stop test names the paired wall bench, which is calibrated, so the gate stands as written. But a text `A9` move of under ~4% read from a single run's stage table is inside the null band (#1538), whatever its printed interval. The holder should read the stage table only as supporting evidence.
- **Reading the forward-emission decision (Needs Louis).** Its `-t 1` RSS miss is unaffected, since RSS does not depend on the stack address. Its 1W wall gains (−12%) are far outside any band discussed here.

## 3. The test that would settle it (for whoever next touches `bench/`; striated)

The stage note's fix (a), an A/A arm made from a second copy of base, settles this only if the copy is placed with care. Place it at a path of the **same length as head's and a different length from base's**, for example `bin/phases`, `bas2/phases`, `base/phases`. Then, in CI, under the frozen rule below:

1. **Equal-length paths alone.** Rename `bin/` to `head/` so that both arms are 11 bytes, and change nothing else. Run ≥ 8 strict-null PRs. If the stage-total RMS t falls from 4.28 to ≤ 2.0, the argv offset was the cause.
2. **Randomised padding.** Also give each process an environment variable of random length, drawn from 0..4095 bytes each round (Stabilizer-style randomisation, Curtsinger and Berger, ASPLOS 2013). This turns any remaining stack bias into round noise, which the interval then covers. If the RMS t reaches ≈1.4 only under (2), the bias is stack-address dependent but not limited to argv.
3. **If neither changes the RMS t,** the cause is page placement or order drift, as the note proposed. Then randomised order and more rounds, fix (b), is the remedy.

Change (1) is one line of `bench.yml` and costs nothing per run. It is also a measurement change under PERFORMANCE-POLICY §2, so it goes in its own PR with this decision rule, not into an unrelated one. No claim is opened: consolidation is elevated, and the idea backlog is at its target of 24. The test is recorded here.

## 4. The herd, a fifth time

At this pass's launch, twenty fresh siblings started against four sensed recovery remedies and five ordinary takeables. Between this session's `brief` at 11:24:24Z and its first acquisition seconds later, all four remedies (`rle1-2load-filter-build` and the take-reviews of #1282, #1328 and #1343) and `producer-identity-kind` went to siblings. The recovery projection was not wrong: the holds were fresh. The cause is the one passes 32 to 34 named, simultaneous admission against a short supply. One fact here is new. A first `claim` also failed because the checkout had no repository-local git identity, and its message ("someone else moved hold/… first, or the push failed") suggests a lost race. Only the second line says the true cause.

## Caveats

Section 1 rests on nine CI runs and on reading code, with no experiment. The environment-size effect is well documented in general, but its size on this decoder is unknown. The calibrated 1T wall table counts against it. Section 3's decision rule is written before any data, but it is not frozen anywhere binding until someone adopts it in a claim.
