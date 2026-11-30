# Worker-count recalibration for the second 0.5.23 candidate

The decoder pin is `c0e9725a41b21c9982ea11db3c4758e169eb370b` on master. The published baseline for the subsequent release preflight is v0.5.22 (`88178376434fea67bcdb08db1eecc4f73f2ed1f6`). Run `bench-recalibrate-0523-r2` from `bench/recalibrate-0523-r2`. The recipe verifies its decoder and Cargo files against the pin.

The first candidate, `d025effb`, failed its release preflight on text at 10 threads. Its worker-count sweep kept every shipped trim. Both verdicts stand. Since that pin, #1783 changed default dispatch on the measured i9 at exactly seven and nine pinned threads. Its separate physical experiment already adjudicated those two counts (evidence `4730cd2d`, readback in `frontier/deltas/2026-11-30-pinned-trim-cliffs-i9-pass.md`). The overlay-dictionary experiment stopped without adoption. This run measures the accepted decoder batch as required by the release runbook.

## Frozen design and prediction

Reuse the worker-count design and decision rule of the first 0.5.23 sweep, recorded in `d491f020:docs/journal/2026-11-30-recalibration-0523-registration.md`. Only recipe, output and registration names and decoder pin change. Preserve the registered pinned grid (4, 6, 8, 10 threads), unpinned grid (4, 6, 8, 10, 12, 16, 20), three corpora, twelve paired rounds, placements, settles and occupancy arms. Keep each placement as one Holm family at alpha 0.025, with the existing wall, RSS, byte and validity guards. Seven and nine pinned threads are outside these families.

The bounded-slab walk already ran in the first candidate. The newly accepted trim has no dispatch case on this grid. We predict that every shipped reference remains, including pinned 10T where 8 workers previously won on Wikidata but lost on text. At pinned 4T the previous 3-worker lazy alternative also split the primary corpora. Neither split warrants a retune without passing the existing rule on the new pin.

Record the physical bundle digest, run commit, decoder pin and both family verdicts. On ADOPTS, carry the retune through its C6 review and then pin the final candidate for preflight. A VOID family requires repair under the existing rule. With no adoption, retain the trims and run the unchanged physical release preflight against v0.5.22 on this decoder. A passing recalibration cannot clear the earlier text regression. The release remains blocked until a valid preflight passes the complete grid, including text 8T and 10T.
