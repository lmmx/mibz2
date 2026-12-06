# Cyclic BWT image certificate

Frozen before execution, 2 December 2026. Source snapshot:
`ed9ce09139c2015fc86a993a9ee80ada61a710e8`.

Question: can stable-LF cycle necklaces certify that a nonempty last column is
in the image of the cyclic BWT, including periodic strings, in linear work?
This is a reference operation for distinguishing genuinely BWT-derived fixtures
from arbitrary permutations. It must not become a decoder rejection condition:
marked n-step emission remains separately defined for other last columns.

Contract: input is a nonempty byte column L. LF maps the i-th occurrence of a
byte in L to its i-th occurrence in sorted F; FL is its inverse. Read each FL
cycle using the F byte at its source. Accept iff all cycle words are primitive
and have the same lexicographically least rotation. Return that primitive word,
its length and cycle multiplicity. Reject empty/non-byte input explicitly.
Claimed bound: O(n+256) work and O(n+256) auxiliary words, using counting, a
visited bitmap, prefix-function primitive checks and Booth rotation selection.
No compact-space or decoder speed claim.

Falsifier: enumerate every binary column through n=12 and every ternary column
through n=8. For each length independently build the complete image set by
sorting all rotations of every source word, then compare every column's verdict.
For every accepted column verify reconstructed word repetition has exactly L as
its BWT; compare FL marked n-byte output to the appropriate sorted source row.
Compare linear least rotation against naive rotations for all these words.
Include malformed inputs and counterexamples to one-cycle necessity, equal
cycle lengths sufficiency and checking only the marked cycle.

Finite budget: at most 30 minutes of investigation, 120 CPU seconds and 256 MiB
RSS for the exhaustive run; stop on a semantic mismatch, preserve it and repair
within the same bound only if the theorem remains justified. No corpus timing,
production edit, root build change, hardware run or new spending.

## First result and distinct run-space refinement

Run 1 at implementation `a37f5ee2`: zero failures; resources and raw results in
`data/run1.*`. This establishes only the registered finite falsifier.

Before second execution: the independent run-gcd quotient at PR #2335 head
`5ea85cb64ac1fbed92cabe2e09b0546a7f44df23` supplies a provisional exact lift
LF_L(q*i+a)=q*LF_K(i)+a. It already treats arbitrary columns and makes no image
validity claim. Draw on its existing mechanism rather than reimplementing its
full-coordinate query/consumer. New refinement: a column is a cyclic BWT image
iff the quotient by the gcd of canonical run lengths has ONE stable-FL cycle.
Build only that quotient and count one cycle; no full-domain visited bitmap.
For valid input q is exactly the number of identical primitive cycles.

Freeze refinement falsifier: reuse exactly the original binary/ternary suites,
compare run-space verdict against both complete image enumeration and Run 1's
necklace checker. On acceptance compare primitive necklace and multiplicity.
Add a trillion-row two-run periodic case, evaluated without dense expansion,
and invalid/malformed run cases. Keep the original cumulative 120 CPU second,
256 MiB and 30-minute budgets. Treat a caller's reduced-row allocation cap as
resource refusal, never a scientific nonimage verdict. No timing comparison.

## Final result

Run 2 at `64b9de18` has zero mismatches in 18,030 columns and 18,564
marked-row comparisons; 18,030 run-space verdicts match both the necklace
certificate and complete independent cyclic-BWT image enumeration. 2,175
columns are images and 15,855 are not. The trillion-row two-run positive and
negative cases need two reduced rows each. Eight malformed dense inputs,
eight malformed run lists and one explicit resource refusal pass.

Actual combined CPU is 4.724 seconds; maximum observed RSS 9,728 KiB. The
receipt gives proofs, scope and full cost accounting. No corpus or decoder
performance was measured. This is a usable source-provenance oracle for
permutation fixtures, and a run-space reduction of that oracle. Its validity
predicate is deliberately distinct from decoder malformed-input behavior.
