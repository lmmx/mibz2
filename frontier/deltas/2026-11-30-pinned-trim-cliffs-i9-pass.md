claim: pinned-trim-cliffs-rescue
by: claude
outcome: done
evidence: PR #1783 head 53501ba93c3203e3f454580e305a22adb3d3fe82 vs base 4447cfa6b40af25eb39ff0640585823289253f5c; origin/evidence 4730cd2d pinned-trim-cliffs/run-20261130T125114Z.tar.gz sha256 735d1d3bb8100566e2825c7116bc65039046d0753f27144d3bf09694ec18e54d

**What was asked:** read the returned physical i9 bundle for the narrowed pinned 7T/9T trims and integrate or STOP under the registration frozen at 49dc89c6aa (`docs/journal/2026-11-30-pinned-trim-cliffs/registration.md`).
**What I found:** frozen verdict PASS, valid. I recomputed every gate from `runs.jsonl` (504 rows, 21 cells x 12 rounds, head first in 6/12 of each cell) rather than trusting `summary.json`; the figures match it to four places.
- Wikidata x4 pinned 7T: wall 0.6188 [0.6112, 0.6265] (bar <= 0.75), RSS 0.3865 (bar <= 0.45; 156.5 -> 60.5 MB), head 7T median 233.0 ms below head 6T 259.0 ms. The 7T cliff is gone: 7T now beats 6T.
- Wikidata x4 pinned 9T: wall 0.8819 [0.8715, 0.8925] (bar <= 1.02), RSS 0.8981 (bar <= 0.92).
- Changed-dispatch guards (text, records, random at pinned 7 and 9): RSS 0.80-0.92 (bar <= 1.05). Walls 0.938-1.002 except records 9T 1.0225 [1.0160, 1.0292] and random 9T 1.0214 [1.0093, 1.0336]: intervals above 1 but under the frozen 1.03 rejection line, so they pass. These are real ~2% small-input costs at 9T, recorded, not gates failed.
- Dispatch-identical null (Wikidata pinned 4/5/6/8/10, unpinned 4-20): wall 0.988-1.019, every interval spans 1; RSS 0.985-1.015. A clean null this time, unlike #1282's.
- Validity: i9-10900K, 20 CPUs allowed; `versions.json` names the exact head and base; the two `ab` binaries differ; `dispatch-base.txt` vs `dispatch-head.txt` differ only at pinned 7 (eager 7/28 -> lazy 6/24) and pinned 9 (lazy 9/36 -> lazy 7/28); all 42 parity rows match libbzip2 length and SHA-256 and all 504 timed rows match length and hash with `termination = success`.
**What changed:** the claim to `done`; this delta. Master moved 11 commits past 4447cfa6 before the merge, none touching `src/`, `Cargo.*` or `build.rs`, so the merged decoder is the measured head's.
**What's next:** this is default-path software, so a release is due (P1, `docs/RELEASING.md`; pinned-only dispatch change, unpinned cells null here). Pinned 5T (lazy 4 under a work-bound bar, or the lazy 4 / lazy 5 pair from synthesis 46) remains an open distinct follow-on; this run kept 5T at base dispatch and measured it null. `segmented-scratch-rss-trim-rescue` was blocked on this hold's `src/parallel.rs`; it is free once the hold is released.
**Caveats:** physical i9 pinned spread only; the predicate stays i9-only. The records/random 9T +2% is inside the bar but is a real cost on small multi-block inputs.
**Incidents:** none
**Utility:** 3 | ships a 38% wall and 61% RSS cut at pinned 7T on the primary corpus and removes the 7T-slower-than-6T cliff.
