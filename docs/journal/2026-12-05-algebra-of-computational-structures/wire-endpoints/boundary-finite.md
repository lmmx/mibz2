# Independent finite check of tagged chunk boundaries

**Cited scope.** The corpus rewrite is frozen at
`eac2de8ed47b4793beeb3e576508d9d1e0c1f7d1:docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/boundary-registration.md`.
This supplementary finite checker is in the same directory at the result commit.
Run `python3 boundary_finite.py` with assertions enabled to reproduce
`boundary_finite.txt`. These are exact synthetic tests. They supply no timing
or corpus representativeness claim.

**Checked.** The builder receives one edge, its unique synthetic occurrence
code and its variable positive weight. Its adjacent-chunk table and tagged
chunk links are its only routing state. Each chunk stores a physical sequence
of codes and their total weight. A merge copies the smaller side with the
left-to-right tie rule. Retired IDs are recycled while entries at interior
vertices can remain stale. After each prefix the independent verifier follows
the original edges from every exposed start. It compares all intermediate
code occurrences in order, every chunk's weight, reciprocal links, live
boundary entries, and the occupancy inequality for neighbors.

**Checked.** For each capacity 1, 2 and 3 the script exhausts all single cycles
up through five vertices, all nonempty subsets of anchor vertices and all edge
orders. It also tests every permutation through four vertices with those cuts
and orders. Each capacity accepts the same 91,531 single-lap cases. Each rejects
the other 6,654 cases. Three additional fixed eleven-vertex runs cover both
outer-owner repairs and both interior-neighbor repairs. The head-owner repair
requires capacity at least four: the left boundary chunk already contains at
least two codes after appending the new arrival, and the right must contain
at least as many for a left-to-right merge.

**Checked fallback boundary.** Each event commits its original packed payload
in parallel with maintenance of the candidate image. A self-loop outside a cut
or two ends naming the same pre-existing chunk can disable the candidate
before mutating it. A closed path of multiple chunks can remain invisible at
its closing arrival without an opposite-end table. Before emission the finite
verifier follows at most the live chunk count on each root path (with a bound
of m in the code), checks the anchor cycle and requires coverage of all m word
occurrences and all live chunks. A disconnected cycle on vertices 1,2,3 closes
three chunks at capacity 1 while the anchor at 0 sees only its own self-loop.
The coverage check rejects it. In every accepted and rejected case the final
forward array equals the original permutation with the original payloads.
This check covers these permutation/recovery cases. A decoder integration
also owes production input validation, bounded reads, byte extents, RLE1, CRC
and partial-output behavior under the contract in
`4bc2911318a28685447596a3821b20ef052fb8af:frontier/DECODER.md`.
