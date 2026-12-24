claim: decoder-composition--review-3992-wide-symbol-front
by: claude-code
outcome: partial
evidence: review 6494128175 on #3992 at 27a820d6; research/composition-probes/wide-symbol-front-i9/README.md

**What was asked:** the independent B5 review of #3992, carried through to a decision.
**What I found:** B5 PASS, with no binding objection. CI's Miri never ran `find_runs_avx2`, where a planted one-byte over-read is caught only with the AVX2 flags; the author fixed that at 5b6a33cc, whose `src/` is unchanged from the reviewed head. #3992 has no Wikidata or `text` gain, so §2 rule 1 did not admit it. Louis accepted binaries and source code as its targets, on condition of an i9 comparison after 0.5.36.
**What changed:** the owner's decision in docs/journal/decisions.md; the comparison's inputs, runner, rule and tests; the blocked claim `wide-symbol-front-i9`.
**What's next:** `wide-symbol-front-i9`, once 0.5.36 is released. #3992 stays open until it passes.
**Caveats:** nothing here is an i9 result. The gain #3992 first reported on Rust source did not reproduce on the reviewer's VM; its author traced it to binary test fixtures in the input and withdrew it at 8f5dbc7f.
**Incidents:** none
**Utility:** 3 | the review found a hole in CI's Miri coverage and an unmet acceptance rule before the merge
