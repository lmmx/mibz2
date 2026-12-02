# Labelled band reversal: frozen question and investigation

## Registration (before implementation and data, 2 December 2026)

Question: can a reverse traversal view of an existing exact labelled band map
reuse every word-DAG node and payload byte, preserve its band count, and compose
correctly without claiming that emitted byte strings have inverses?

Contract: a full-domain permutation p of [0,n), n >= 1, with finite byte word
U(x) emitted on departure from x. Its reverse view maps y to p^-1(y) and emits
reverse(U(p^-1(y))). Empty words and multiple cycles are legal. Each band is a
half-open integer interval with constant displacement and shared word ID from
one existing Words arena. The view reverses emission order lazily; it does not
change byte values, decode UTF-8, negate words, or silently move a marked start.
A reverse walk matching a forward walk of k edges starts at p^k(x). No claim
about original BWT backward source labels is made without that edge shift.

Primary sources at baseline 4b221fbe1109 (full pin to be recorded below): existing
labelled-band-composition/check.py and its receipt. Reuse its Words, Band,
validate, compose and dense fixture/reference adapters; do not copy a second
permutation implementation. Existing sparse adapter and selective first-return
constructor work remain outside this contribution.

Proposed results to falsify: (1) image-sort and displacement negation provide an
exact reversal with B records and no new word-DAG nodes; (2) semantic maximal
band counts are invariant under reversal; (3) reversal is an involution and an
anti-homomorphism of labelled composition; (4) reversing a k-edge path from its
endpoint emits exactly the reversed original output, including multibyte and
empty labels; (5) coordinate inverse composition cannot cancel a nonempty word
in the free byte-string monoid. A tiny witness must distinguish label transport
from reversal and cancellation. No novelty claim for these algebraic facts.

Smallest falsifier: two-cycle with one edge labelled ab and the other c. Check
both starts, k=0..5, and composition against explicit row/byte lists. Exhaust all
permutations with labels chosen from {empty, a, bc} through n=5, and all paired
permutations/binary labels through n=3. Seed 1,000 maps up to n=128 and arbitrary
DAG parenthesisations, plus invalid domains/covers/images/word IDs. Cross-check
independent dense results, not only inverse round trips. For giant words, use a
shared doubling DAG of 2^40 emitted bytes and inspect bounded prefixes/suffixes
only: forbid expansion, prove/measure node retention independently of output
length. A cursor consumes requested output only; output cost cannot be erased.

Freeze bounds: at most 90 active work minutes, local resources only, each full
finite run <= 120 CPU seconds and 256 MiB RSS; no workstation, timing comparison,
new spending, root code, catalogue, or production claim. At most one repair to
fix a failed implementation without changing the proposed mathematical rules;
retain all failed run outcomes and distinct changes here. If a proposed theorem
fails, preserve counterexample and narrow its statement without relabelling the
original rule as passed. Deliver reusable functions, reproducible checks and
one receipt naming the next concrete constructor/consumer use. Python allocation
measurements are not packed-layout byte counts or decoder prices.

## Pre-data source-pin correction

The full checked-out baseline is 6dadb1630b66595778abf9dfc12c797a7e37ee1a.
The short 4b221fbe1109 above was a brief's coverage-snapshot field, not HEAD;
retain this correction rather than replacing the frozen text. Registration
commit: ab82a939. This operation consumes the full-domain reference only; the
stated sparse first-return adapter remains outside scope. The giant word is
3 * 2^40 bytes (three-byte leaf doubled 40 times), a stronger size check than
2^40, with the same traversal bound and no comparative timing claim.

## Evidence and disposition

Implementation commit 0054c5c2. Initial invocation did not run the checker because
this environment has no /usr/bin/time. Replaced that external measurement wrapper
with Python resource.getrusage and RLIMIT_CPU/RLIMIT_AS, preserving the frozen
120-second/256-MiB limits. No implementation repair or failed mathematical arm.

The first executed run passes: 31,287 exhaustive maps, 2,372 pairs, 1,000 seeded
maps/DAGs and eight rejected invalid inputs. All n<=3 maps also exhaust starts
and edge counts 0..2n+1; the two-cycle ab/c witness checks k=0..5 explicitly.
Resource observation: 2.917 CPU seconds, 12,160 KiB peak RSS. No timing comparison.
The deterministic finite.json SHA-256 is
1644d11e4b3606ae180ae4e709fb2c1d51c47e0acd0149ea9ea7577a4f331f01.
The giant-word case has length 3,298,534,883,328, 42 original DAG nodes, three
literal payload bytes, zero added reverse nodes, and exact 31-byte prefixes in
both directions. Full expansion was replaced with an exception to catch misuse.

Verdict: exact structural operation, with reusable reverse_view, word_bytes and
Walker.path. This resolves reversal semantics and storage, not bidirectional
consumer performance. All proposed rules survive the finite falsifier and have
the scoped mathematical arguments in the product receipt. Around 35 active
minutes used including source reading, leaving about 55 of the 90-minute bound;
no extra variant is justified to answer the now-resolved structural question.
The next meaningful question is matched consumption of forward and reverse
views on an existing labelled first-return product, with lane placement, entry
coordinates, output order and both directories charged. Existing constructor
and incubation claims can consume this operation; no production adoption follows.

Budget clarification: the 35-minute entry above is a conservative contribution
charge including remaining documentation/integration, not a measured elapsed
or CPU observation. Lease acquisition was 01:36:55 UTC; the first evidence
commit was 01:42:21 UTC. The 90-minute limit and 55-minute uncharged remainder
are not reset by this clarification.
