# Worker-count recalibration for the combined 0.5.26 candidate

The combined 0.5.26 candidate is master after three owner-directed production changes merge (owner direction, 14 December 2026, #3311):
- whole-output first-touch, #3294;
- the pinned-4 lazy 3/12 retune, #3312;
- the whole-block pool's dispatch from ten threads unpinned, #3317.

The decoder pin is **pending**. The recipe refuses to run until `PIN` is set to the exact master commit that contains the merged candidates. If a candidate is excluded, the pin is set to the master commit without it, and the delta says which candidates it contains. The base for the subsequent §3.5 preflight is 0.5.25 (`py-0.5.25`, `f09176f1`), the last published release. Run `bench-recalibrate-0526` from `bench/recalibrate-0526`. The recipe verifies its decoder, Cargo files and `.github/ci_scope.py` against the pin.

## Why the sweep is required

All three candidates change what a worker costs, or which decoder runs, on the default path. So RELEASING §5c.1 applies:
- #3294 moves the output's first-touch faults onto a helper thread.
- #3312 changes the kernel at pinned 4.
- #3317 replaces the stream decoder with the whole-block pool at the i9's unpinned cell from ten threads.

## Frozen design

The 0.5.25 design is reused (`2026-12-13-recalibration-0525-osf-registration.md`, and through it the 0.5.24 design). It keeps:
- the pinned grid 4, 6, 8 and 10 and the unpinned grid 4, 6, 8, 10, 12, 16 and 20;
- the three corpora (Wikidata ×4, text, random) and twelve paired rounds;
- the same placements, settles, guards and memory gate;
- each placement as one Holm family at α 0.025, scored by `bench/two_arm.py` at the recipe's commit.

There are two changes, both made before data and both forced by the candidate rather than chosen.

1. **The pinned-4 reference is the shipped trim.** From #3312 the default pinned at 4 is lazy `mibz2-occ-3-12`, so it becomes the reference at pinned 4.
   - The cell's candidates are its neighbours `mibz2-occ-2-8` and `mibz2-occ-4-16`, and the former eager trim `mibz2-oce-3-12`.
   - These replace the eager-referenced cells `oce-4-16`, `oce-2-8` and `occ-3-12`, so the pinned family keeps 14 cells.
   - `tests/recalibrate_arms.rs` now asserts the shipped arm at pinned 4 is `mibz2-occ-3-12` and adds its neighbour triple. It passes on master plus #3312 and #3317 (4 of 4).
   - The DRAM diagnostic's pinned-4 reference follows the same change. It decides nothing.
2. **The guarded architecture choice is in the sweep** (§5c.2). A third family, run unpinned at 10, 12, 16 and 20 threads, compares #3317's shipped dispatch `mibz2-dp-pool-from-10` against its forced stream path `mibz2-dp-stream`.
   - Its setup is the same as the other families: same corpora, rounds, settle (2 s), primary corpora and guards, one Holm family of four cells at α 0.025.
   - The shipped arm refuses any run in which the dispatch is not the registered one, or in which the pool fell back, so it cannot silently compare the stream decoder with itself.
   - This family is not redundant with #3317's own §2c screen. That screen compared the pool with the stream path *without* first-touch. In the combined candidate, the stream path has first-touch and the pool does not (its output is appended, `extend_from_slice`). Only this family measures whether the dispatch still wins against the stream path as it will actually ship.

Architecture, effective workers, window and placement are recorded per cell, as before: occupancy arms name them, the pool runs 9 workers with a window of 4 blocks a worker, and both run unpinned.

## Prediction, recorded before the data

- **Pinned and unpinned stream families.** First-touch removes serial page-fault work from the reader thread. It does not change per-block worker cost, so every shipped reference should stay, including the new pinned-4 lazy 3/12 against the eager 3/12 it replaced. #3312's evidence was 0.6707 [0.6604, 0.6812] on Wikidata at a69b94ad. Text at pinned 4 is the known risk: it failed §3.5 on 7 December and was 1.0117 [0.9930, 1.0308] at a69b94ad.
- **Dispatch family.** The pool should still win at 10 threads (#3296: 0.8445 [0.8316, 0.8577] against the stream decoder without first-touch). The margin should shrink by about first-touch's share of the stream path's wall time (#3294: 0.8177 at Wikidata 10T). That brings it close to parity: roughly 0.8445 / 0.8177 ≈ 1.03 if the two gains were independent. They are not cleanly separable, so the honest prediction is **inconclusive at 10–20 threads, with a real chance that the stream path wins**.
- No MONODROMY prediction is computed (§5c.3). That is recorded as not run, not as agreement.

## Rule and consequences

The rule is the existing one, unchanged; memory is weighed under PERFORMANCE-POLICY §2 rule 4 as amended on 14 December 2026, through the scorers at the recipe's commit.
- **A stream-family ADOPT** is recorded (C2). It needs its C6 review and then the final §3.5 on the retuned pin.
- **Dispatch family, stream path FASTER** at a count (shipped/forced wall interval wholly above 1 on a primary corpus): the pool's dispatch does not ship at that count in 0.5.26.
  - The release narrows `pool_workers` to the counts where it did not lose, or drops the dispatch for 0.5.26 if it loses everywhere.
  - That change is a C6 adoption registration with one independent review (§5c.2), and the final §3.5 runs on the narrowed pin.
  - This judges the dispatch as composed; it does not overturn #3296's frozen verdict, which compared different arms.
- **Dispatch family, pool FASTER or inconclusive:** the dispatch ships as merged.
- **A VOID family** is repaired under the existing rule; the other families' verdicts stand.
- **No change anywhere:** the §3.5 preflight at the pin against `py-0.5.25` is the gate.

Record the physical bundle digest, run commit, decoder pin, the candidates the pin contains, and every family's verdict. Publication stays blocked until `bench/release_preflight.py verify` passes on exact-pin evidence.
