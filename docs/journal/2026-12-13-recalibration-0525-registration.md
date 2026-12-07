# Worker-count recalibration for the 0.5.25 candidate (completing the 0.5.24 crate)

The decoder pin is `628eb52d564be004a290eeb3f18bcb03bbd6649f` on master. The published baseline for the subsequent release
preflight is v0.5.23 (`76f3a3ae8208501a0b73db6a90f485efc3deaea6`), the last release whose crate
and Python package both published. Run `bench-recalibrate-0525` from `bench/recalibrate-0525`. The
recipe verifies its decoder, Cargo files and `.github/ci_scope.py` against the pin.

## Why a release, and why the sweep

PyPI has 0.5.24 (`py-0.5.24`, `a62c6de6`). crates.io refused the crate with HTTP 413, so it is
still at 0.5.23, and there is no `v0.5.24` tag. The packaging exclude is now on master (#3252,
recovering #2713, owner-authorised on 13 December 2026). The owner granted no §3.5 exception
(docs/journal/decisions.md, 13 December 2026: "do not waive performance gates"). So the crate is
completed by the next ordinary release from master, 0.5.25, gated in full against v0.5.23.

The worker-cost paths changed after `fad4dc5a`, the 0.5.24 recalibration's pin:
`src/open.rs`, `src/open/outq.rs`, `src/open/endpoint.rs`, `src/rle.rs`, `src/lib.rs` and new
modules. Every addition is feature-gated research (`out-scratch-flat`, `compact-flat`,
`pooled-division`, `ideal-construction`), except one default-path edit: `induced_shipped`, an
`#[inline]` wrapper that calls the unchanged `induced` when neither flat feature is on.
`src/parallel.rs`, which holds the trims, is unchanged. `release_preflight.py` treats these paths
as worker cost and fails closed, and RELEASING §5c.1 requires the sweep whenever the trigger may
apply. So the sweep runs at the new pin.

## Frozen design and prediction

Reuse the 0.5.24 recalibration design unchanged: `docs/journal/2026-12-02-recalibration-0524-registration.md`,
as re-pinned by `2026-12-07-recalibration-0524-a6a-registration.md` (branch
`bench/recalibrate-0524-a6a`, `f48b0fad`). Only the recipe, output and registration names and the
decoder pin change. The recipe is `f48b0fad`'s, merged onto master. The merge resolved one
conflict, between independent additions to `.just/bench.just`. Its harness changes to
`examples/ab.rs` (the `mibz2-oce-` arms) and `tests/recalibrate_arms.rs` are carried over
unchanged.

Keep the registered settings:
- pinned grid 4, 6, 8, 10 threads; unpinned grid 4, 6, 8, 10, 12, 16, 20;
- the three corpora (Wikidata x4, text, random) and twelve paired rounds;
- the existing placements, settles and occupancy arms;
- each placement as one Holm family at alpha 0.025, with the existing wall, RSS, byte and validity
  guards.

Seven and nine pinned threads are outside these families.

Prediction, recorded before the data: the default decoder does the same work per block as at
`fad4dc5a`, so the 7 December sweep should replicate. Every shipped reference stays, except
pinned 4 threads, where lazy `mibz2-occ-3-12` should again beat the shipped eager
`mibz2-oce-3-12` on Wikidata (7 December: 0.7749 [0.7665, 0.7835]), with text inconclusive. No
MONODROMY contention-model prediction was computed for this candidate (§5c.3). That is recorded
here as not run, not as agreement.

That pinned-4 retune has already failed the binding gate once. The 7 December §3.5 preflight of
the retuned candidate `3c008980` against v0.5.23 found text at 4 threads 1.0373 [1.0133, 1.0619],
and the retune was reverted (`frontier/deltas/2026-12-07-release-0-5-24-a6a-preflight-fail.md`).
This registration leaves the decision rule as it is. It states beforehand how the existing rules
apply if the retune adopts again: the ADOPT is recorded (C2), and shipping it still needs its C6
review and a §3.5 PASS on a retuned candidate. Until then the release candidate keeps the shipped
trims, and its §3.5 preflight at the pin judges it. A different pinned-4 mechanism, such as a
route-aware cell that keeps text eager, is out of scope here.

Record the physical bundle digest, run commit, decoder pin and both family verdicts.
- **ADOPTS (any other cell):** carry the retune through its C6 review, then pin the final
  candidate for preflight.
- **VOID family:** it needs repair under the existing rule.
- **No adoption:** keep the trims. The physical release preflight (`bench-release-preflight`)
  at the pin against v0.5.23 is the gate.

Publication stays blocked until `bench/release_preflight.py verify` passes on exact-pin evidence.
