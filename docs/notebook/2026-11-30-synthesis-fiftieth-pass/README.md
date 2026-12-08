# Synthesis, fiftieth pass: the 0.5.23 text cell is a layout tail, and its repair is waiting on the wrong file

Pass 50 covers the deltas merged between pass 49 (`60ba9a1e`) and master `ea0e0916` on 30 November
2026 (40 deltas). One thread dominates them: v0.5.23's §3.5 i9 gate failed on text at 10T, and
the P1 repair claim that came out of it sits behind a hold on `src/open.rs`. Three independent
findings, read together, say the repair does not need that file, and that the next action is a
fresh candidate rather than a code change.

## The three findings

1. **Text executes identical code in both arms** (`2026-11-30-explore-lane-walk-text-route.md`,
   `docs/notebook/2026-11-30-text-never-reaches-the-lane-walk.md`). On the i9's exact text bytes,
   0 of 15 blocks reach any open walk at 8, 10 or 20T or on the lazy 1T route; all fall back to
   `Segmented`. The candidate adds lane-walk functions only, and moves 326 of 338 unchanged-size
   decoder functions within their 64-byte line (the scanner's `decode_runs_bmi2`: offset 0 → 16
   in a 32-byte window).
2. **A layout effect on text is real and small, on another machine.** The §3.2 CI bench's
   open-route arm (`mibz2-workers-lazy` 1T, Xeon 8573C, Benchmark 46418069640) read text 1.024
   [1.018, 1.031] (`2026-11-30-release-0-5-23-handoff.md`). By finding 1 that route also runs
   no changed code on text. A tight interval on identical executed code is a layout cost of about
   2%, not chance.
3. **The i9 failure is that effect's noisy tail, not a thread-count systematic** (this pass,
   `analyse.py` on the bundle, `tables.txt`):
   - text across the grid: 1.002, 1.021, 0.994, 1.019, **1.039**, 0.991, 0.994, 1.005 (1–20T).
     The failing cell's base wall is 26 ms, and dropping its single worst round (round 7, 30.1
     vs 25.4 ms) leaves 1.027.
   - no 10T-wide shift: the six non-Wikidata corpora at 10T split three up (onebyte 1.018,
     pattern 1.024, text 1.039) and three down (random 0.998, records 0.995, runs 0.985); at 8T
     they average 0.998. The `others_busy` reading is not systematically higher on candidate runs
     across cells.
   - multiplicity: the frozen rule judges 16 primary cells, each failing when the two-sided 95%
     interval lies wholly above 1. Under an exact null with independent cells that is a 33%
     chance of at least one FAIL per run. A real ~2% text cost raises it further. The rule is
     frozen and stays as it is (C2); the point is only how to read a lo95 of 1.0010.

## What they mean together

- **`lane-walk-text-regression-repair`'s owned paths no longer match its work.** It owns
  `src/open.rs` and `src/open/lanes.rs`, and is therefore blocked behind the
  `a6b-overlay-dict-rescue` hold (brief: "Not takeable … overlaps live hold"). Its original
  hypothesis (a `lanes::fits` row threshold) is falsified, and options (a) and (b) in its question
  both edit those files. Nothing text executes lives there. The remaining hypotheses, layout and
  i9 reproducibility, need a new candidate and the existing recipes, not those files.
- **d025effb cannot publish whatever the repair finds.** Master's decoder inputs have moved since:
  `git diff --stat d025effb origin/master -- src python Cargo.* pyproject.toml build.rs
  examples/ab.rs` shows `src/parallel.rs` (the pinned-trim dispatch, `pinned-trim-cliffs`, i9
  PASS). §3.5 needs a new pinned candidate, its §5c recalibration and its own preflight in any
  case. That run is the reproducibility check, at no extra cost and without repeating d025effb.
  RELEASING §3.5 requires it to show text 8T and 10T recovered against v0.5.22, the last known
  good release.
- **If the fresh candidate fails text again, the repair is layout-neutral.** The evidence then
  supports a ~2% text cost from code placement, not from executed work. Candidates are fixed
  alignment of the scanner's hot functions and `Segmented`'s walk in both arms (a build-flag or
  attribute change). The 32-byte JCC build (#1119) failed its own Wikidata adoption gates, so
  that particular flag is a dead end for adoption. Price the narrower alignment first.
  A revert (option b) would give up Wikidata's −7..−11% at 8–20T for a cell the change does not
  execute.
- **Sequencing with `a6b-overlay-dict-rescue`.** Its i9 bundle (`origin/evidence 811ca233`) has
  returned unread. If it adopts, it changes `src/open.rs` again, and the next candidate should
  include it, so that one recalibration and one preflight cover both. If it stops, the candidate
  is current master. Either way the release waits on that readback, not on the repair claim.

## A second blocked port

`ideal-parts-model-renewal`'s remaining step (1) is to port the driver `examples/character.rs`
(2,188 lines) from `origin/bench/ideal-matrix-next`. That driver imports `mibz2::character`, an
event-ledger module with `cfg(feature = "character")` hooks in `src/open.rs` (4),
`src/parallel.rs` (9) and `src/lib.rs` (5), none of which exist on master. The port is therefore
a `src/` change through `src/open.rs`, in the same hold collision, and a 0.5.23 performance input
until publication. A lean driver over the oracles' existing public surface (`tests/ideal_oracles.rs`
already drives Record and Replay through `BzReader::parallel_workers` and reads the removed-work
counters) avoids `src/` entirely, but loses the ledger the VOID rule "removed-part busy time at
most 5%" reads. The renewal's holder should choose between those, after 0.5.23.

## Not covered

The permutation-atlas deltas (valuation, constructor golf, product discovery, incubation) and the
editorial deltas are not read here beyond their claim lines.
