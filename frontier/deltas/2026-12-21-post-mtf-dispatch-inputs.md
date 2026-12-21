claim: post-mtf-dispatch-inputs
by: codex
outcome: done
evidence: 1f416ec83, bench/ab-validation-inputs.json, research/composition-probes/post-mtf-dispatch/i9/validate.py

**What was asked:** Carry the six-arm recipe's dependencies into the new content-based workstation validation.
**What I found:** The initial full local trace found 13 uncovered inputs, including the common assembly checker and the other fixture directories. After declaring the inputs, the strict trace found zero omissions. All 14 validation-key tests passed.
**What changed:** Added the entry for bench-post-mtf-dispatch-i9 only, retaining the full build inputs and the explicit v5 reference plan.
**What's next:** Keep a live recipe row at the eligible reviewed pin under the normal queue reservation. Check the exact validator manifest at that pin.
**Caveats:** This proves coverage on the local checkout. Its key changes when the sources or row change. No queue or workflow change.
**Incidents:** none
