claim: permutation-product-discovery--open-head-refinement
by: codex
outcome: done
evidence: research/permutation-product-probes/open-head-refinement/RESULTS.md

# Open first-return output does not directly identify Phi-chain endpoints

The existing retained set skips required heads or stops before the next head.
The abcabcxabcabcy LIMIT=1 graph has two seven-step edges but hides four heads and
three source rows; LIMIT=16 retains all rows and prematurely ends both long chains.
Head 1's seven-step span copies only six bytes from position zero.

A sufficient refinement R union H union (S-1), followed by one weighted graph
traversal, gives exact length, next head, source head/offset and absolute position.
All 61,837 primitive binary<=14/ternary<=9 words pass at five limits, checked against
scalar psi and independent sorted rotations. Construction, mapping and dictionary
length extraction are explicitly unpriced; this is not a <0.8r contraction claim.
The one-pass adapter charges its short-chain touches and O(m') storage/work.

Utility: 2 — rules out the direct Open-count substitution and supplies an exact
conditional adapter and runnable checker for the missing retained-set refinement.
