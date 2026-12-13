# AT-1: affine labels in direct gap doubling

Claim: permutation-product-discovery--at1-gap-affine-doubling.
Source: `7ac0be045a254e1d841058fc85403c3c0526ded6`, placement note in
`docs/journal/2026-12-08-exchange/2026-12-10-placement-claude.md`.

## Before data, 10 December 2026

Question: can piecewise pointer doubling on the partial gap map compute chain
ends and reverse head membership while retaining a bound in run count? Compare
constant distance labels with affine distance labels. Input is maximal BWT run
records, primary row, selected run heads; primitive single-cycle BWT only.
Output is chain span, next head, source-row head/offset and absolute position.
A span is not a guaranteed copy length. The scalar control stops on actual run
heads, not accidental adjacency across unequal F symbols.

Finite budget: two active hours, local stdlib Python only, no target-machine
claim. Exhaust all primitive binary words through length 14 and ternary words
through length 9. Include the named trace, Fibonacci and binary de Bruijn families,
and the explicit family a^(n-1)b. T_{k,L} is unspecified in the source, so do not
invent its definition; leave that family unmeasured unless a source is found.

Decision rule: every returned tuple must agree with independent scalar ψ walks.
A family with unbounded work/r refutes only the stated doubling representation,
not every possible partial interval contraction. Report preprocessing, interval
intersections and lookups, output work, r-node ranking and scalar verification
separately. No aggregate is a machine-cycle count. Try affine labels as the
specific rescue for constant-distance fragmentation, preserving both results.

Closest prior: `research/composition-probes/piecewise-pair-composition/RESULTS.md`
(STOP on Open's retained one-/two-code map at 1.69 rows/piece); this studies the
run-interior partial map before row wiring and carries distances, not words.
The scoped derived-construction and run-gcd STOPs were read and are not reopened.

## After the first census, before the two-run modular family

The 61,837-case census was exact. Affine labels rescue a^(n-1)b storage,
but Fibonacci words still fragment at r=2. A simpler explicit witness is
T_m = a^m b a^(m-1)b, m>=2, n=2m+1, whose BWT is b^2 a^(n-2).
The next discriminating check measures m in {2,4,8,16,32,64,128,256,512,1024}
and verifies the proposed alternating modular-distance proof. This adds a named
family; it does not supply the source's unspecified T_{k,L}. No changed bar.
Preprocessing was changed from comparison-sorting r records to stable symbol
buckets (O(r) for the byte alphabet). Re-run the census to preserve the exact
ledger for the final source, not to change its verdict.

## Comparison added after reading the 09:45 source

The new `026d55c0783345c6e8e6f6df48f21b50cfdf0a8a` source supplies
`selective_phi/phi_paths.py`: direct gap elimination settles memberships by
moving marks, avoiding a full row-to-distance table. Preserve an exact extracted
`paths`/`charts` reference and compare all tuples plus b+s+K counts in the same
finite panel. This is a distinct baseline from doubling; its Python list moves
and mark handling are not counted as constant-time runtime. The source already
refutes piece-count-only bounds for scalar cuts and same-winner phases, so this
investigation claims only its stronger obstruction for contiguous affine
row-to-distance representations, not a new universal contraction lower bound.
