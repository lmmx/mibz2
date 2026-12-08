# Disconnected rotation anchors: frozen investigation

Question: can the floor-sum first-return constructor be extended from one interval
to a nonempty disjoint union A of J intervals, without row or orbit enumeration?
Source: PR 2337 at 84c5986ac4f9ff3d31e4096af8f16690d687e630, particularly
research/permutation-product-probes/rotation-return-floor-sum/rotation.py.
This source is provisional pending integration. Its research is not repeated.

Contract: p(x)=(x+d) mod n, n>=1, 0<=d<n, original coordinates; canonical ordered
nonadjacent nonempty integer anchor intervals inside [0,n). Constant finite byte
word W (possibly empty) labels every source visit. Construct exact positive
first-return bands on A, retaining original displacement, base-step count and
repeat label W^k. A marked row has a separate nonnegative first-entry operation,
or None when its cycle misses A. Arbitrary gcd and multiple cycles are legal.
This is not a generic BWT constructor or a decoder malformed-input predicate.

Candidate operation: union hit counts sum interval counts; binary search finds
first positive return. A maximal band's clearance is the minimum clockwise
distance from every intermediate orbit residue to every anchor left endpoint,
computed via shifted modular maxima. Charge J at every such query, K output
bands, coefficient sizes, literal bytes, lookup and emitted bytes. Claim only
output-sensitive O(K J log^2 n) arithmetic construction and O(J+K+|W|) fields;
no universal three-band bound for disconnected anchors is assumed.

Pre-data rule: accept only with a proof of exact first-hit/clearance semantics
and independent dense differential falsifiers, original-coordinate coverage and
image bijection. Exhaust all rotations/nonempty anchor subsets through n=8;
500 seeded n<=100 cases; entry and bounded full/partial labelled consumers;
invalid contracts; huge integer examples constructed without row expansion.
Find and preserve a smallest finite counterexample to retaining the connected
three-band bound if one appears. No real-corpus timing or speed/adoption claim.

Budget: one 45-minute contribution after acquisition; at most 180 aggregate CPU
seconds for finite checkers, 256 MiB per checker. Distinct repairs retain prior
outputs. No workstation, production, catalogue, governance or spending changes.
Stop with the scoped usable operation or an explicit falsifier/obstruction.

Selection: advertised recovery acquisitions 2342 and 2295 lacked a declared
handoff; 2253 overlapped bootstrap recovery. Mathematical integrations 2340,
2330 and 2337 were acquired by another active participant. This distinct
investigation draws on 2337 without claiming or changing its scope.
