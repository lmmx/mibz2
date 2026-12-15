claim: decoder-composition--osf-production-port
by: claude-code
outcome: partial
evidence: [registration](../../research/composition-probes/osf-production-port/adopt/ADOPTION.md); candidate a3b9f3e2 on research/osf-adopt; base master b29a2686; #3246 (OSF replicates from src in the pool, 0.8582 at 10 threads)

**What was asked:** the shortest legitimate production-validation path for OutScratchFlat against the shipped decoder (owner, 13 December; decisions.md "release completion as one campaign"). Both physical OSF results so far are inside the research pool (`pooled-division`), not the shipped `BzReader`, and none measures text.
**What changed:** registered a C6 adoption confirmation, four i9 panels (`bench-osf-adopt-i9`, `-text`, `-runs`, `-pattern`). They use #2663's adoption harness and frozen rule, imported unchanged, on the shipped default decoder: candidate `default = ["out-scratch-flat"]` against master. There is no screen step; the two pool replications stand in for one.
**What's next:** one independent pre-data review, then the ready tags at the reviewed head of `research/osf-adopt` and four queue rows (standing workstation authorisation), then readback with `adopt.py`. On ADOPT, the production PR proceeds through CI's paired bench and the merge gates; the release follows RELEASING with no gate waived.
**Caveats:** `records`, `random`, `onebyte` and guards at other counts are covered only by CI's paired bench. The qualification carries to a later head only with the decoder inputs unchanged.
**Incidents:** none
