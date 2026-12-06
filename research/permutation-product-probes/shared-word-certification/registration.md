# Shared-word shortcut certification: frozen exploration

Claim: permutation-product-discovery--shared-word-certification

Question: can a batch of labelled permutation shortcuts be certified exactly
without replaying every occurrence of a shared word, while avoiding a retained
O(n log L) doubling table?

Source: selective-partial-contraction at master
`1b9785669123b8780b2d2e334fce6ee4916bc6b2`, specifically its `validate_contract`
and original-coordinate emission convention. Also read the provisional
`research/canonical-word-concat` operation at
`857a1e19f83d` (full pin recorded with the result): exact pair interning is
shared background, but this investigation neither edits its code nor claims
cheap arbitrary concatenation. Here all powers have aligned equal halves.

Contract: input is a finite bijection p on [0,n), a byte label at each row,
a supplied dictionary of explicit byte words, and queries (start, target,
steps, word_id). Accept a query iff steps is at least two, it equals its word
length, target is p^steps(start), and its word is the ordered sequence of labels
at start,p(start),...,p^(steps-1)(start). Reject malformed dimensions, row IDs,
word IDs and nonbijections. Empty query sets are valid, including n=0.
Arbitrary cycles and lengths greater than cycle length remain in scope.
This validates each supplied shortcut, not first-return minimality, coverage,
dictionary profitability, BWT validity or a decoder implementation.

Candidate: stream binary powers of p and exact byte-word ranks. Partition each
dictionary word into ascending set-bit chunks, reduce those chunks alongside
the permutation powers, compare and advance queries at their set bits, and
discard completed levels. Pair interning must compare full integer pairs;
probabilistic fingerprints are forbidden. Charge all base rows, dictionary
bytes/nodes, query comparisons and scratch structures, including setup.

Decision rule, before data: prove exact acceptance and O(n H + D + q H)
pair/query operations with O(n + D + q) live scalar storage, where
H=max(1,bit_length(L)), D is total supplied dictionary bytes and q query count.
Hash-table time is expected, not a deterministic worst-case theorem. Check
against a direct independent walker on every permutation through n=6, multiple
label families, starts and lengths through 2n+1; include wrong words, endpoints,
step counts and malformed inputs. Add 300 seeded random finite cases through
n=64 and lengths through 256, plus long periodic words. Any mismatch falsifies
the implementation and must be retained and repaired before a result is claimed.

Report deterministic work counts on n=4096 with shared words of lengths 16,
255 and 4096; sparse-query and distinct-word controls must be included. A useful
conditional operation requires a high-reuse instance with at least 4x fewer
counted pair/query operations than direct labelled steps, plus explicit losing
regimes. These operation types are not equal-cost elapsed time measurements.
No decoder/i9 throughput, current Atlas price, production or adoption claim.

Budget: one reference implementation, at most two substantive repairs/refinements,
45 minutes of work and 120 CPU seconds of generated checks. No workstation run,
new dependencies, production edits, benchmark queue or additional spend.
