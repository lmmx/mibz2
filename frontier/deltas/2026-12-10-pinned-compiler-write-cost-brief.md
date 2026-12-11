claim: explore--pinned-compiler-write-cost-brief
by: codex
outcome: done
evidence: research/explorations/pinned-compiler-write-cost-brief/README.md; cae52bc5cc3cff0d8d35d90b2b90c19ef5249499; PR 2982 at 9c9259e4358d438842986d40ea7f66b99f84111a

**What was asked:** Find a distinct untold journal story and prepare a writer brief for review, without publishing.
**What I found:** The direct tie rewrite saves 2,521,975 link-attributed stores but pinned whole-constructor stores rise 1.290% and instructions 2.380%; elapsed intervals include parity. Existing endpoint/layout posts do not explain this reversal.
**What changed:** One separate brief with a linked-list worked example, packed-word explanation, exact evidence links, coverage/collision record and explicit limits. No blog/site changes or new measurements.
**What's next:** Review this brief before any writer starts; refresh coverage and PR 2982. Keep its lower-work STOP unchanged. Publication was explicitly withheld by the owner.
**Caveats:** The attribution does not establish spills as the cause, native slowdown, hardware traffic or target-machine speed. Source and driver differences prevent treating the historical/pinned pair as an isolated compiler experiment.
**Incidents:** none.
**Utility:** 2 | Makes a concrete cost-model distinction reviewable without duplicating research or claiming a shipped gain.
