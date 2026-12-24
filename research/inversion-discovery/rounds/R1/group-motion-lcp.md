# R1 / group-motion-lcp — Group motion law and LCP-interval sharing with monotone resume

Status: CHECKPOINT 1 (laws derived; measurement script being written). 2026-12-24. Build-free.
Raw outputs and scripts: `rounds/R1/group-motion-lcp/`.

## Question
Can a decoder emit each shared prefix of an LCP interval once and resume each member strand by rank
arithmetic on whole groups (groups of rows moved together through run space by psi / LF, split only at
L-run boundaries, images kept as sorted lists), with charged work scaling with compressed structure (runs r,
groups, splits) rather than per-row probing of n or m rows?

## Mechanism (exact) — laws (checkpoint 1; proofs sketched, numeric checks pending)

Conventions as BRIEF section 1. Heads = rows h with h = 0 or L[h-1] != L[h] (r of them). Phi cuts =
times sa[h], h a head (the Phi parse, census-text L3).

- **G1 (psi motion of a group).** G = [a,b) inside F-bucket c. psi(G) = the occurrence ranks
  a-C[c] .. b-1-C[c] of c in L (stable sort), order preserving. psi(G) is an interval iff psi(a) and
  psi(b-1) lie in the same maximal L-run. In general psi(G) = one piece per c-run it meets.
- **G2 (LF motion of a run).** An L-run [s,s+w) of c maps by LF onto [C[c]+rank_c(s), +w): never splits.
- **G3 (LCP sharing).** If lcp[y] >= l for a < y < b then all rows of [a,b) spell the same l bytes and
  psi^i is order preserving on [a,b) for i <= l.
- **G4 (pair persistence = remaining Phi phrase).** For adjacent x, x+1 with lcp[x+1] >= 1:
  psi^j(x+1) = psi^j(x)+1 for j = 1..J iff none of psi^1(x+1) .. psi^J(x+1) is an L-run head.
  Proof: psi(y+1) is the next c-occurrence after psi(y) (stability), so it equals psi(y)+1 iff
  L[psi(y+1)-1] = c, i.e. psi(y+1) is not a head; F[psi^{j-1}(x)] = F[psi^{j-1}(x+1)] for j <= lcp by G3.
  Hence the break level brk(x) = (next Phi cut strictly after sa[x+1]) - sa[x+1], and brk(x) <= lcp[x+1]+1.
- **G5 (no merge inside a group).** While the members of G share >= 1 byte at level i, the pieces of
  psi^{i+1}(G) are at least those of psi^i(G): the gap rows between two pieces start with the same byte,
  so their images are c-occurrences lying between the two pieces' images.
- **G6 (piece formula).** For an LCP interval G = [a,b) of depth l and i < l:
  pieces_i(G) = 1 + #{x in [a,b-1) : brk(x) <= i}. Motion work (one run-space move per piece per level):
  **PS(G) = sum_{i<l} pieces_i = l + sum_{x in [a,b-1)} max(0, l - brk(x))**.
  Band-space work (a piece needs a move only at levels where it sits in a thin run, i.e. retained):
  PS_band(G) = sum_x #{retained levels i in [s(x), l)}, s(a) = 0, s(x) = brk(x-1).
- **G7 (rigid groups are invisible to Open's band coordinates).** A piece at level >= 1 is a block of
  consecutive rows with one L byte, so it lies in one maximal L-run: either all its rows are retained or
  none. Rigid members therefore have identical Open return times; the group is a twin set.

Consequence to test: group rigidity is the minimum over internal pairs of the remaining Phi-phrase length,
so an LCP group is never more rigid than its best twin pair (#283) or Phi phrase (#119); after the first
break, sorted-list motion costs one move per member per level. Measurement decides whether sharing
(k members per group, groups shared by several copy targets) makes PS(G) small per served byte.

## Exactness
(pending numeric law checks)

## Counts
(pending)

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)
