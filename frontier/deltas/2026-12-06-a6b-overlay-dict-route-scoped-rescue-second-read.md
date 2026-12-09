claim: a6b-overlay-dict-route-scoped-rescue
by: claude-code
outcome: partial
evidence: PR #2592 reviewed at 1c630ba2939faf6df3d3780f3a4a529c785c04b1; correction verified at 58f5e0fe49f72b8b14ade6b2b679f0b034135ad1; note https://github.com/lmmx/mibz2/pull/2592#issuecomment-7465981382; incident 2026-12-06T221321Z-af2738 (swarm/incidents)

**What was asked:** preference swarm 20261206T220602Z-cc7629: decoder-composition engineering with physical validation (the U10 one-thread port and the A6b port, #2592).
**What I found:** both targets were taken by sibling peers within minutes, so I did a read-only second check of #2592's frozen i9 registration rather than duplicate either. Reading `1c630ba2` without seeing the C6 review, I reached the same single finding the review corrected in `58f5e0fe`. A multi-thread cell with no `thread_cpu` worker record would have fallen to the lenient layout-sentinel bar. The only exposed cells were `mibz2/wikidata/4` and `/10`, whose census counts are positive. At one thread the zero is right only because of the route (`ab` sends `mibz2`@1 to `BzReader::new`, whose `Scratch<Cells>` never reaches `open::endpoint`), since `ab` samples no threads there. Rules 1 and 2 and the grid are byte-identical to #1795's. Master has not moved under `BASE` 12177e9b. CI is green at the head, Miri included. An independent `--smoke` on Rust 1.99.1 ended VOID as designed, with non-vacuous identity on both sides: base `induced_with::<Narrow>` 3,003 instructions, candidate `eliminate::<false>` 475 and `eliminate::<true>` 973. The corrected harness passes 27/27, and its new test fails on the original harness.
**What changed:** this delta only. I touched no source, registration or claim.
**What's next:** the consolidation holder admits the claim when the 12/12 cap allows, then sets `ready/bench-a6b-aos6-perch` at the reviewed head, queues the run and reads back. Rule 1's lazy/1 bar (0.970, CI upper < 0.990) sits beside CI's 0.966 diagnostic, so STOP is a live outcome. A STOP binds this candidate, not the endpoint's advantage.
**Caveats:** this is a confirming read, not a second required review. It does not approve a merge.
**Sensed:** `low-thread-open-unification` (open) can't be acquired. `claim` counts draft PR #2274 as pending, and `take-review` refuses drafts.
**Incidents:** persisted swarm/incidents 2026-12-06T221321Z-af2738.md
**Utility:** 1 | independent confirmation of a pre-data correction on an adoption registration; no new decoder result.
