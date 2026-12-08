# Uniform run-divisor quotient: frozen exploratory contract

2 December 2026. One bounded contribution, at most 45 minutes implementation,
verification and write-up, at most two CPU minutes per finite verification run;
ordinary integration and repairs may follow within the existing lease/custody.
No timing comparison, workstation work, production change or adoption claim.

Question: given canonical byte run-length encoding of a nonempty last column L,
does a common divisor q of every run length certify stable LF/FL as q disjoint
copies of a smaller labelled permutation? Can we construct that quotient before
materialising the n-row table, and recover original coordinates and marked
forward output exactly for arbitrary columns (not only valid cyclic BWTs)?

Source: src/open/lanes.rs already uses the identity that a periodic text's BWT
repeats every column byte; src/bwt.rs and src/open.rs already repeat a short
marked cycle. This is a certified generic operation and its limits, not a claim
that periodic BWT scaling or cycle repetition was previously unknown.
Source revision: e6a3fa8ecc1f4eae008ea86dd7a2a754d03d9cef.
Atlas historical F1b/F4a concern return contraction, a distinct operation.

Freeze before data:
- q divides every canonical run length. Preserve original row x=q*i+a,
  source label F[x]=L[FL[x]], LF, FL, all cycles, arbitrary mark, and n-byte
  marked output (short cycles repeated). Maximum q is the run-length gcd.
- Verify every binary column through n=12 and ternary column through n=8;
  each divisor of the run gcd; every row's coordinate maps, every cycle, and
  every marked n-byte output. Check maximality over all divisors of n.
- Verify expanded binary columns through base length 7 at q=2,3,5;
  300 deterministic random canonical columns (seed 20261202, lengths 1..128,
  alphabet 0..7) expanded at q=2..17. Check all coordinates/cycles and three
  deterministic marked outputs on larger random cases.
- Reject empty/noncanonical RLE, non-byte labels, non-positive/non-integer
  lengths/divisors, overflowing n (>2^32-1), nondivisors and invalid marks.
- Exhibit histogram-divisor insufficiency and gcd=1 despite a short marked
  cycle. These limit the selection certificate, not correctness of q>1.
- PASS means the proof, independent dense reference and bounded differential
  suite agree without exceptions. Any mismatch blocks the operation until a
  justified repair is recorded. Preserve all attempts and findings.
- Charge selector O(r) gcd work, reduced-column materialisation, both reduced
  tables, coordinate mapping, cycle buffer and n output bytes. Dense reference
  is verification-only; never describe a stored output transcript as the
  quotient. No hardware throughput or current decoder price follows.

The existing cycle-aware baseline already takes the quotient cycle length d
steps, not q*d. Only full-row construction/storage and duplicated off-cycle
work are candidate savings. If q=1 there is no structural reduction. Real-corpus
prevalence and paid decoder composition remain unknown and require a subsequent
eligible use of this operation; no synthetic result qualifies those claims.
