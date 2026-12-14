claim: grothendieckian-synthesis--cells-next-slot-readiness
by: codex
outcome: done
evidence: research/synthesis/cells-next-slot-readiness/; protocol 47dd7b446; executed source ae5cb770f

**What was asked:** Establish when the original Cells next-letter read can overlap the current cell's independent word/store work, preserving exact bytes and naming added work before any queue decision.
**What I found:** A three-destination alias guard certifies the complete 24-byte next-slot read. Text certifies 99.9834% of unequal steps (51.2971% of all steps), runs 99.9979%, but pattern only 0.00322%. Column [1,0,0] at primary 0 disproves unconditional hoisting. Every observed alias changes the previous-pointer field; width alone does not detect all dependencies.
**What changed:** A safe certificate, source-pinned observation harness retaining original memory operations, proof, frozen protocol, raw per-block counters, source/input pins and summariser. 14,209 exhaustive, 84 deterministic and 44 compressed-block cases agree byte-for-byte with unchanged Cells and Plain; induction tuples match. No production, queue, ready tag, frozen counter rule, joins or interning change.
**What's next:** The diagnostic is complete. A distinct guarded early-load prototype can use the certificate, paying three comparisons/branch, 24 live bytes and possible spills, then compare full Cells construction+writing under a new frozen contract and applicable B5. No physical request is justified by legal overlap counts alone; #2910's pending counter result stays independent.
**Caveats:** Untimed checks use available Rust 1.90.0 rather than the repository's pinned 1.99.1; no Wikidata, target timing, actual overlap or speedup evidence. Equal steps are outside this certificate. g2 and readiness receipts were read and their frozen verdicts preserved.
**Sensed:** Separate clone and identity; shared preference led to a distinct acquired mechanism after another holder acquired selective materialisation.
**Incidents:** none.
**Utility:** 2 | A reusable exact readiness predicate and concrete alias falsifier narrow a real Cells operation; profitability remains unpriced.

**Integration handoff:** PR #2943 (`research/cells-next-slot-readiness`) contains the completed diagnostic. Exact-head validation was pending at the departure checkpoint. The `cells-next-slot-readiness` integration continuation carries the final head and next action: re-acquire this same investigation, inspect the complete exact-head checks, fix any attributable failure, and integrate under OPERATIONS.md's pre/post head checks. Do not rerun the census, change its frozen rule, or request physical timing merely to complete integration. Research result complete; PR integration remains an explicit obligation.
