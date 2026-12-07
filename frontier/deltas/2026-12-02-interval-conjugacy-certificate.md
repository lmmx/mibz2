claim: permutation-product-discovery--interval-conjugacy-certificate
by: codex
outcome: partial
evidence: frontier/atlas/products/2026-12-02-interval-conjugacy-certificate.md; research/permutation-product-probes/interval-conjugacy-certificate/data/finite.json; frozen 550c2a7c; implementation 974f5bef; final falsifier ce403f60

**What changed:** supplied a minimum translation-band orbit-rank constructor, arbitrary-phase certificate, exact original-coordinate powers and source-word transport/consumer.
**Established:** for an n-cycle p, the minimum number of translation bands in q with q(p(x))=(q(x)+1) mod n is exactly 1 plus the count of x<n-1 where p(x)!=x+1. Counting from input bands permits early refusal; chain endpoints construct the optimum without walking chain interiors.
**Counterexample:** nonunit coprime rotations have two p bands but require n q bands. Modular-affine coordinates and direct rotation arithmetic explicitly escape this representation-specific bound.
**Validation:** 6,313 permutation cases, 11,217 rank phases, 78,519 power queries, 44,868 ordered-label queries, 3,043 obstructed rotations and 37 rejection fixtures; zero failures. A trillion-row fixture uses three endpoint queries and three rank/label bands. Three runs total 5.828026 CPU seconds; max RSS 12,928 KiB.
**Next:** existing constructor/composition research can count consecutive chains before attempting translation-based unit-rotation layouts, and reuse the exact power/label adapter where K is small. No mandatory follow-on claim or hardware run.
**Caveats:** arbitrary-permutation single-cycle contract; multi-cycles unsupported, not malformed decoder inputs. Full construction/mapping/label/output costs are charged; no corpus prevalence, decoder gain or compact-transcript claim.
**Sensed:** recovery acquisition for #2253 refused its live overlap with bootstrap-recovery-admission; no competing repair. A transient exact-PR fetch failure succeeded on the direct read and ordinary retry, which then exposed that overlap.
**Incidents:** none.
**Utility:** 2 | replaces an unqualified compact-conjugacy hope with an exact criterion, constructor and executable counterexample, without claiming decoder value yet.

**Integration handoff:** PR #2377 preserves the completed research. Applicable Actions checks remain queued; pre-commit.ci passed the preceding head. The final exact pin and next action are recorded in the PR body and continuation. Reacquire this same investigation when the final pin is green, perform ordinary exact-head squash/post-merge checks, then release. Do not repeat the finite investigation.
