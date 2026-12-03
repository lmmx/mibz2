# Interval conjugacy certificate: frozen investigation

2026-12-02. Claim: permutation-product-discovery--interval-conjugacy-certificate.
Baseline c4c0a30821d3bdc7de837daa8252fb1bdaa737f8. Sources: the labelled-band
composition receipt and the historical row-renumbering STOP in dead-ends.tsv.
This does not retry that measured layout mechanism or make a performance claim.

Question: for an n-cycle p represented by full-domain translation bands, can we
construct and certify a minimum-band translation conjugacy q to the unit rotation
r(y)=(y+1) mod n, without walking n rows when p has long consecutive chains?
Can the resulting original-coordinate power operation preserve arbitrary source
word labels and marked rows, and expose a precise compactness obstruction?

Conjectured rule: let E count x in [0,n-1) with p(x)!=x+1. Every translation
conjugacy has at least E+1 bands. Collapsing maximal consecutive chains and
ordering their K=E+1 endpoints cyclically constructs a conjugacy attaining K.
If their endpoint graph has multiple cycles, reject this single-cycle contract.
A non-unit coprime rotation has only two input bands but requires n conjugacy
bands, so small input band count alone cannot guarantee a compact orbit ranking.
This scoped obstruction is not a bound on affine/modular or other representations.

Inputs: n>=1; full-domain bijective integer translation bands; optional exact
finite byte-word source labels on a full partition; finite chain materialisation
cap. Outputs: q and inverse in original coordinates, minimum band count, exact
p^k queries and transported labels with bounded-step emission. Positive original
step counts remain distinct from output byte lengths. Multi-cycle maps must be
reported unsupported, never interpreted as malformed decoder data.

Decision rule: prove the rule or retain a constructive counterexample; accept the
reference only if differential endpoints and ordered labels match direct dense
walks, input validity checks reject malformed examples, and symbolic large-domain
fixtures require work proportional to records and chains rather than n.

Finite falsifier frozen before code/data: enumerate all permutations through n=7;
all possible orbit-rank phases for every n-cycle to test minimality; compare
power endpoints at every start for exponents -n-1,-1,0,1,n-1,n,n+2; compare
variable-word labelled emissions (including empty words) at lengths 0,1,n,n+3.
Add 300 seeded permutations through n=80 (seed 202612025), 100 structured
chain fixtures, non-unit coprime rotations through n=101, and n=10^12+1
structured fixtures without dense expansion. Reject invalid partitions, images,
labels, coordinates, budgets and chain-cap exhaustion explicitly.

Budget: <=300 aggregate checker CPU seconds, <=256 MiB checker RSS, <=90 minutes
wall including implementation, proof, repair, evidence and integration. No timing
comparison, target-machine run, production code, new unsafe code or catalogue
changes. Record all validation executions/resources; preserve failed arms if any.
Charge band discovery, chain graph, q/inverse and label directories, all temporary
records, copied byte output and arbitrary-integer arithmetic. No hidden dense
row table or decoded transcript may be called compact.
