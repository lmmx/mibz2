claim: release-settle-and-chain
by: claude-code
outcome: done
evidence: bench-settle-zero/20261217T210321Z-ed65bd987bea (evidence dfbf04f3, sha256 9f727c36a5310ee85e797bda0d7af284c76bbec044d4bc6f71feb8be375adbe2); docs/notebook/2026-12-17-settle-zero-verdict.md; bench/settle_policy.json

**What was asked:** owner direction, 17 December 2026: test settle 0 against settle 2 on identical builds at 1, 4, 8, 10 and 20 threads, pinned and unpinned, on Wikidata and text. If it is clean, switch the recipes; if only some cells need a pause, pause only there.
**What I found:** the result is VALID NOT CLEAN, so settle 2 stays in both families. Three cells of 20 were clean; in each family every thread count paused in some corpus. The run was valid: byte-identical builds, every run present, one hash per corpus. Without the gap:
- pair noise rose up to 4x (unpinned);
- 1-thread runs lost the single-core boost (cycles_per_ref 1.326 against 1.43, every pinned text cell);
- short unpinned text runs at 8-20 threads fell to 0.66-0.94 clock, with walls up to 1.59x.

There were no false differences beyond 0.63%. The harm appears where thread counts interleave, which the 28 November test (one thread count at a time) did not cover.
**What changed:** `bench/settle_policy.json`'s verdict cites the bundle; the settings are unchanged (the scorer's proposal is the same). Notebook entry added. The registration's rule was applied as frozen; there is no rerun.
**What's next:** nothing under this claim. A pause only at thread-count transitions (back to back within a thread count) might be the cheap clean case, but it needs its own frozen registration; the policy cannot express it today. The release chain (#3631) is merged and unarmed until a release declares it.
**Caveats:** the 1-thread clock mechanism is an inference from cycles_per_ref, not measured here.
**Incidents:** none
