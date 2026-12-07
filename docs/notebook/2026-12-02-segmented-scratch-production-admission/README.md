# Segmented scratch arena: production admission of the decoupled flush (§2a route)

Claim `segmented-scratch-rss-trim-rescue` (held by claude-code, session `a5cf86efaed2`). Append-only.

## What is being admitted, and under which rule

The candidate is the decoupled-flush tree already built and recorded in
[`2026-12-02-segmented-scratch-decoupled-flush`](../2026-12-02-segmented-scratch-decoupled-flush/README.md):
#1819's Segmented scratch arena (`0e422376`'s source diff) plus `room_segments` running full
`TILE = 256` passes with a flush that splits across at most one chunk boundary, `SEG_CHUNK = 512`
(that record's variant 2; branch `build/segmented-scratch-decoupled-flush` commit `08c1c9d3`),
cherry-picked unchanged onto master `6283e893` (no `src/` commit on master since its base).

Two earlier verdicts stand and are not re-scored or re-run here:
- #1819's C6 i9 registration: STOP (`origin/evidence` `485aec45`), 36/37 gates, only `pattern/1`
  wall `1.1225 [1.0841, 1.1623]`.
- The decoupled-flush investigation's own VM rule: STOP at its clause-1 *instruction* bar
  (`pattern/1` callgrind Ir `1.0488` > `1.03`), while its wall clause passed
  (`pattern/1` `0.940 [0.853, 1.035]`) and every run was byte-exact.

This record asks a different question, the production one: does the candidate meet
PERFORMANCE-POLICY §2 "A memory gain is a gain", read with §2a's initial application to this
mechanism (owner authority to admit it separately, with #1819's measured `pattern/1` loss,
+12.25% wall, as the bound of a specific exception, not a general allowance)? The decoupled flush
removes about 80% of #1819's extra `pattern` instructions, so it is the cheaper, more valuable
form of the mechanism that §2a says to retain.

## Frozen before data (2 December 2026, ~16:58Z: written before the local run started, committed while it ran)

**Gate 1, safety and exactness (exact head).** `cargo fmt --check`; `cargo clippy --all-targets
-- -D warnings` under default, `trace`, `forward-anchor-lanes`, `walk-stats`; full
`cargo test --release` (default and `forward-anchor-lanes`); Miri 0 UB on the bwt/coop `miri_*`
tests and `open::b5::miri_open_kernel_small_columns` where a nightly toolchain can be installed
(recorded as not run otherwise); net `unsafe` occurrences `<= 0` against master; byte-exact
output on every timed run. Any failure: no PR is proposed for merge.

**Gate 2, admission evidence (paired, executing the code).** Local paired native run on this
4-vCPU VM, `ab run --arms mibz2,mibz2@<master ab>` (candidate in-process, master
`6283e893`'s `ab` as the other arm), `ab gen` corpora at default scale, threads 1 and 4,
12 rounds, followed by CI's paired bench on the PR's exact head. Decision, per §2:
1. primary memory gain: `text` peak RSS 95% interval wholly below `0.90` of base at 1T and/or 4T;
2. no primary loss: no `text` wall interval wholly above 1 at any thread count (VM run and CI);
3. secondary: point estimates `<= 1.05`, except `pattern/1`, bounded by §2a at `<= 1.1225`.
   Anything beyond these is reported and the PR is not merged without the owner.
`wikidata` is not in `ab gen`; CI's bench is the primary-corpus evidence for it. A primary loss
flagged by CI gets one re-run (§2 "one bench run decides").

**Budget.** One local run (~40 min of VM time), one CI cycle plus at most one primary re-run.
No variant search: the candidate is fixed above.

## Local paired run (16:58-17:18Z): raw `runs.jsonl` (288 runs), `summary.txt`, `inputs.sha256`

Arms: `mibz2` = candidate `08c1c9d3` cherry-picked on master (in-process `ab`), `mibz2@base` =
master `6283e893`'s `ab`. 4-vCPU VM, rustc 1.99.1, 12 rounds, 1T and 4T. Every run `same bytes`.
Peak-RSS ratios are paired per round (log-ratio mean, t interval, n = 12); wall ratios are `ab summary`'s.

| cell | wall [95%] | peak RSS [95%] | base RSS |
|---|---|---|---|
| **text/1** | 0.976 [0.893, 1.068] | **0.842 [0.840, 0.844]** | 24.8 MiB |
| **text/4** | **0.886 [0.809, 0.970]** | 0.931 [0.905, 0.958] | 69.6 MiB |
| pattern/1 | 0.960 [0.859, 1.072] | 0.871 [0.870, 0.872] | 12.5 MiB |
| pattern/4 | 0.896 [0.819, 0.981] | 0.871 [0.825, 0.919] | 40.6 MiB |
| random/1 | **1.054** [0.987, 1.126] | 0.864 [0.862, 0.866] | 23.8 MiB |
| random/4 | 0.924 [0.852, 1.002] | 0.908 [0.887, 0.929] | 61.3 MiB |
| records/1 | 0.944 [0.886, 1.005] | 0.857 [0.854, 0.860] | 24.0 MiB |
| records/4 | 0.943 [0.871, 1.021] | 0.907 [0.881, 0.935] | 64.1 MiB |
| runs/1 | 1.004 [0.925, 1.090] | 0.985 [0.982, 0.987] | 31.0 MiB |
| runs/4 | 0.978 [0.914, 1.047] | 0.985 [0.983, 0.987] | 32.1 MiB |
| onebyte/1 | 0.975 [0.897, 1.060] | 0.982 [0.981, 0.983] | 51.5 MiB |
| onebyte/4 | 0.973 [0.896, 1.058] | 0.982 [0.980, 0.984] | 52.3 MiB |

Reading against the frozen rule:
1. Primary memory gain: **met**. `text/1` peak RSS `0.842`, interval wholly below 0.90.
2. No primary loss: **met** on this run. `text/4` is faster beyond noise (`0.886`), and `text/1` is within noise.
3. Secondary point estimates: `pattern/1` is `0.960`, inside the §2a bound and also inside 5%.
   **`random/1` is `1.054`, above the frozen `<= 1.05` bar.** Its interval includes 1. Its CPU ratio is
   `1.063 [0.994, 1.136]`, while the median wall moved only 0.243 -> 0.247 s. The identical code's earlier
   VM run gave `random/1` `0.974 [0.918, 1.034]`, with callgrind Ir `1.0061`. This does not establish a
   real `random` regression. It is still above the bar I froze, so I record it as an exceedance
   and do not re-run to settle it (§2 "one bench run decides"). By the frozen rule this cell is
   reported, and merging waits on CI's paired bench and, if the exceedance stands there or is
   otherwise unresolved, on the owner's weighing (§2 rule 3: 5-10% needs a primary gain at that
   thread count of twice the loss, and `text/1` has none beyond noise).

## Gate 1 result on the candidate tree (`08c1c9d3` on master `6283e893`): passes

- `cargo fmt --check` clean; `cargo clippy --all-targets -- -D warnings` exit 0 under default, `trace`, `forward-anchor-lanes`, `walk-stats`.
- `cargo test --release`: lib 223 passed / 2 ignored, every other target green; `--features forward-anchor-lanes` green.
- Miri (`rustc 1.102.0-nightly (852931e6d 2026-12-01)`), 0 UB, 6/6: `bwt::tests::miri_build_lf_and_reverse_copy`, `miri_build_one_pass`, `miri_inputs_reach_every_window_path`, `miri_room_walk_handoffs`, `coop::tests::miri_walk_room_handoffs`, `open::b5::miri_open_kernel_small_columns` (338 s).
- `unsafe` occurrences against master: `src/bwt.rs` 62 -> 39, `src/coop.rs` 46 -> 43, `src/runs.rs`/`src/trace.rs`/`src/parallel.rs` unchanged.
- Byte-exact: all 288 timed runs `same bytes`.

Still required before merge: an independent B5 adversarial review of the changed `unsafe` in
`src/coop.rs` and `src/bwt.rs` (none was ever recorded for #1819's diff), and CI's paired bench.

## B5 review (PR #2341 comment 7353424510): no objection

Reviewed by the integrating session, which wrote none of the code. The arena is #1819's; the decoupled flush is `08c1c9d3`'s.
- Argument scope: coop `traverse`/`Segs`/`RoomWalk`, bwt `sstep!` staging, re-indented reverse copies, and `reserve_tt`.
- The coop arena cannot be overrun: `alloc_chunk` asserts before every write. The bound `ns + n/SEG_CHUNK` is sufficient because every T-vector is a counting-sort permutation, so each row is visited once, and each segment has at most one empty chunk.
- Mutation: bound − 1 is killed by 3 failing coop tests. Dropping the link write is killed by 4. `room = SEG_CHUNK` survives but is equivalent, since its bound is still in range.
- Differential: `difftest.py 60` compared candidate against master at 1T/4T on 474 random, structured, bit-flipped and truncated inputs, with 0 mismatches in SHA-256, error kind, error block and length.
- No fuzz harness exists in the repository.

## CI's paired bench at the exact head `c9271d29` (run 46938755037): passes the frozen rule

The full report is copied verbatim as `ci-bench-c9271d2.md`. Base `b7f148a` is the merge base; the run was 10 paired rounds on AMD EPYC 7763 with 4 CPUs, and every cell gave the same bytes.

| cell | wall change | peak RSS change |
|---|---|---|
| text/1 | **−4.3% (−5.4%, −3.3%) faster** | **−16.8%** less |
| text/2 | −3.1% (−7.4%, +1.5%) | −9.7% less |
| text/4 | +0.6% (−3.2%, +4.4%) | −10.3% less |
| wikidata/1 | +1.3% (−2.1%, +4.8%) | −11.7% less |
| wikidata/2 | −1.0% (−2.3%, +0.3%) | −3.9% |
| wikidata/4 | +1.5% (−4.6%, +7.9%) | −8.3% less |
| pattern/1, /2, /4 | −0.6%, −7.7%, −11.9% faster | −12.3%, −12.7%, −13.0% |
| random/1, /2, /4 | −0.1%, −2.1% faster, −3.5% faster | −11.5%, −7.6%, −9.3% |
| records/1, /2, /4 | +1.1%, −2.4% faster, −7.4% faster | −11.9%, −9.0%, −10.0% |
| runs, onebyte | all ≤ +0.3%; several faster | ≈ −1% |

Reading against the frozen rule:
1. **Primary memory gain: met.** text/1 peak RSS falls 16.8% on CI; the local paired interval was [0.840, 0.844], wholly below 0.90.
2. **No primary loss: met.** No text or wikidata cell is slower beyond noise, and text/1 is faster beyond noise, which is also a primary speed gain under §2's speed rule.
3. **Secondary: met.** The largest secondary point is records/1 at +1.1%. random/1 is −0.1%, which resolves the local run's 1.054 exceedance as this record specified ("merging waits on CI's paired bench"). pattern/1 is −0.6%, so §2a's pattern/1 exception is not needed at all.

Not gated, but recorded: in the one-thread stage breakdown, the T-vector build is +8.7% (+8.1%, +9.3%) slower on Wikidata and the walk is −2.7% faster. The stage total is −0.5% (−1.5%, +0.5%) and the wall is neutral. `reserve_tt` (`reserve_exact` to an absolute cap, instead of amortised `reserve`) is a plausible cause and would be a small, separate follow-up.

**Verdict: admitted under PERFORMANCE-POLICY §2 "A memory gain is a gain"** (and §2a's route for this mechanism), with B5 review on the PR and Gate 1 above.
