claim: permutation-constructor-golf--wavefront-rank-popcnt-dispatch
by: claude-code
outcome: done
evidence: frontier/atlas/constructors/2026-12-08-wavefront-rank-popcnt-dispatch.md; research/permutation-constructor-probes/wavefront-rank-popcnt-dispatch/INVESTIGATION.md; research/permutation-constructor-probes/wavefront-rank-popcnt-dispatch/data/SHA256SUMS
verdict: STOP (popcount-free rank); attribution confirmed in instructions

**What was asked:** take one, preferring constructor golf. The 7 December wavefront receipt named popcount-free rank as the residual lever for `wf1`'s baseline-build loss (1.143 against `v4d` on the i9, 0.970 native) and attributed the build gap to the rank's software popcount without measuring it.
**What I found:** in instructions (callgrind, `wf1` construction plus consumer over 116 held-out blocks), adding `popcnt` to the baseline build removes 715.9M of the 748.1M instructions that separate it from a skylake build (95.7%), all inside `construct_wf`. A popcount-free rank (per-byte cumulative counts plus a 2 KiB table) recovers −4.6% of that excess as first built and +26.9% with a SWAR-built table, against a frozen 75%; under skylake it is 11.5% worse than `popcnt`. Runtime-dispatched `POPCNT` (the stop walk's 16 November pattern, `unsafe`, B5) is the only instruction-level remedy left, and it is worth building only if this route becomes a production candidate (it is about 2× four-lane Open).
**Validation:** all eight binaries byte-exact on 15/15 fixtures, 14/14 suite, guards and 233/233 Wikidata; unit test checks rank on every row; registration and both amendments frozen before their data.
**What changed:** a standalone probe crate (copy of `wf1` at `bdd9a455` plus a feature and an `irwf` command), record, raw logs and callgrind outputs, receipt, dead-ends row. No `src/`, root `Cargo.*`, queue or catalogue edit.
**What's next:** nothing on this route. For rank-heavy constructors, read a baseline cell only beside a `+popcnt` build or runtime dispatch.
**Caveats:** instructions, not time. VM timing (attempt 1) was INVALID: control spread 1.44–1.62 against a 1.25 bound. The skylake build stands in for the registered native build, because valgrind cannot execute this VM's AVX-512.
**Gap:** 0 ms of decoder-composition lead 0's 16 ms.
**Incidents:** none
**Utility:** 1 | Settles a named lever and an unmeasured attribution cheaply; no record, no gap movement.
