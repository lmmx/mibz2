# Completed-source copies through Open's output storage

Investigation: `decoder-composition--open-deferred-copy-storage`.
Source base: `440cdb3a117fd8fdf58b818e7600d21b1c4eca32`.

## Frozen scope, 10 December 2026

T113/T115 count retained visits and certificates. This independent prerequisite
asks how a completed ordinary source survives the real `src/open/lanes.rs`
storage lifecycle. No change to production, no physical timing, no cache claim,
and no change to the held T115 census. Review the 11:56 census and 12:21 reuse
note at `4bdc83fcd77be130e06ac7697fcd1c28f59d10ee` as inputs.

Develop a reference storage adapter using segment-relative byte coordinates,
not pointers into recycled slabs or append-order output. Feed only audited,
completed ordinary-source copy jobs, reserve every skipped byte, preserve every
segment until its source obligations are discharged, then order output, fix
copies, discard off-cycle segments and perform periodic repetition. Test source
and destination slab boundaries, tail-only segments, lane refill, source storage
relocation, arbitrary job order, same/cross-segment jobs and periodic off-cycle
sources. The model may use synthetic segment tapes; this does not establish
availability of certificates in an actual retained graph.

Decision rule: an exact model and proof of relocation invariants, or a minimal
counterexample and scoped obstruction. Report mapping, reservation, publication
and fix-up obligations separately. No timing or production acceptance follows.
Budget: 90 minutes active work, at most 10,000 deterministic small scenarios and
100 large-slab scenarios; no workstation. A model mismatch must be fixed or
reported, never excluded after seeing it. Keep the original test parameters.
