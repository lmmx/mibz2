# Merge overlapping return maps with two independent prefix coordinates

**Operation:** `weighted-overlap-return-union`. **Disposition:** exact sparse-edge
operation with a proof and executable finite falsifier. It complements
[nested return induction](2026-12-02-nested-return-induction.md): instead of
removing more anchors from one map, merge anchors retained by two maps. It is
not a compressed-band constructor, consumer benchmark or decoder speed claim.

## Contract

Let p be a finite permutation in original row coordinates, with an arbitrary
finite byte word L(x) on each source row; empty and multibyte words are allowed.
For subsets A and B, the two inputs are certified positive first-return maps
R_A and R_B of the **same p and source labels**. Every edge stores its destination,
positive number of original p steps, an exact word identity, and access to that
word's byte length. Words may be compressed; the constructor never reads or
expands their payloads. Input representations and their provenance are paid
preconditions, not supplied by this operation.

Write C=A intersect B. Every input-map cycle must meet C. This can be checked
using only R_A and R_B. Under the certified-input assumption it is equivalent
to requiring that every p-cycle meeting A union B also meets C. Both empty maps
are allowed. A nonempty map paired with an empty one is rejected by this uniform
interface; a caller that independently knows the empty case can use the other
map directly. A marked row in A union B retains its original identity and exact
positive-return semantics. A start outside the union still needs an entry adapter.

The output is R_(A union B), with each emitted word represented by a **prefix
view of one existing outgoing input-edge word**. The view records the original
word identity and prefix byte length. It allocates no literal transcript and
requires no access to p, per-base-row labels, dense rank/select or word-DAG
step-splitting. The original word storage remains live and fully charged.

## Construction and proof

Start at a common anchor c. Follow R_A until the next common anchor d, recording
for every encountered A row its cumulative original-step count t and cumulative
emitted-byte count z from c. Do the same with R_B. Because both maps derive from
p, they reach the same d with the same total t and z. Their row lists are two
subsequences of one positive p-orbit segment.

Merge these two lists by t. Strictly positive edge step counts make each list
strictly increasing; equal times must identify the same common row and byte
offset. The merged list is exactly the chronological A union B encounters
between c and d. For successive events (x,t,z) and (y,t',z'), output destination
y and step count t'-t. Choose the outgoing A edge at x when x belongs to A,
otherwise its outgoing B edge. Its endpoint is another union anchor, so y
cannot lie after that endpoint. The first z'-z bytes of its word are therefore
exactly the original source words from x through the row before y.

Repeat for every c in C. Common-anchor arcs partition every covered cycle, so
every input edge is traversed exactly once in this construction and every union
row gets one output edge. The result is a permutation of the union with the
original cyclic order. Fixed points, identical or nested sets, multiple cycles,
and periodic words all obey the same positive-return argument. Following any
marked union row for one or several laps gives the same ordered labels as p.

**Step position and byte position are separate coordinates.** Empty words can
give different rows the same z; multibyte words can advance z faster than t.
Sort by t and slice by differences in z. Replacing either coordinate with the
other is incorrect. Existing aggregate edge words and their lengths suffice:
there is no need to recover the individual label boundaries inside those words.
This is why the operation also works for arbitrary finite source words.

The reference checks map bijections, original row and word identities, positive
integer counts, nonnegative word lengths, common-cycle coverage, matching common
arc endpoints and totals, simultaneous events, and local slice/count bounds.
These checks do **not** prove equal word contents or a common underlying p.
Inconsistent labelled inputs can pass the structural validator; certification
against a common source remains an explicit contract, as in nested induction.

## Two constructive obstructions

**No common-cycle coverage:** on four rows, let p=(0 2)(1 3) and
q=(0 1)(2 3), with every source word empty, A={0}, B={1}. In both worlds R_A
and R_B are singleton self-returns of two original steps and empty words.
Nevertheless R_(A union B) has two self-returns for p and swaps 0 and 1 for q.
Even complete edge weights and words cannot recover missing cycle connectivity.
This is an information obstruction in the stated input model, not a claim that
union is impossible when some additional common-cycle certificate is supplied.

**No original-step information:** compare the cycles (0 1 2 3) and (0 2 1 3),
again with empty source words, now A={0,1,3}, B={0,2,3}. The two inputs have
identical destinations and words after deleting step counts; both have common
anchors. The union is all four rows and its order differs. Positive step counts
resolve the interleaving. This example concerns arbitrary source words; for
one-byte source labels, exact word byte lengths already provide step counts.

## Paid costs and useful boundary

For a=|A| and b=|B|, construction and structural validation use O(a+b) dictionary
operations and integer additions/comparisons, with expected constant-time
hash-table access. The algorithm performs exactly a+b input-edge traversals
in the construction proper and writes a+b-|C| output edges. It retains O(a+b)
metadata, including the two inputs, output, coverage state and current arc
streams. Arithmetic has its actual integer bit cost; this is not constant time
for unbounded integers. Coordinate sorting can replace hashing at O((a+b) log(a+b))
comparison cost. Output payload expansion and writing remain fully paid.

A possible packed output record uses 28 bytes: u32 source and destination,
u64 original-step count, u32 word ID, u64 prefix byte length. This requires the
corresponding range bounds and excludes hash capacity, alignment, input maps,
word lengths, retained word-DAG/literal storage, temporary events and emission
scratch. It is a field count, not measured Python storage or a compression result.
The symbolic fixture intentionally exceeds these fixed-width bounds and uses
Python arbitrary-precision integers. It has three input edges, two output edges,
a 101-digit original-step length and a 201-digit word length, with no payload.

This is useful when independently selected anchor indexes must be combined and
already share a sentinel on each represented cycle. A single marked BWT row
only certifies coverage for its own cycle; arbitrary or periodic multicycle
inputs need the stated coverage test. The operation cannot merge compressed
bands in time proportional to their band counts without another argument; its
output is an explicit sparse edge map. A next implementation can use this as
an oracle for band-space union or for combining independently built selectors,
charging both input constructions, retained words and the union work. No new
incubation, catalogue price, production adoption or workstation run follows.

## Reproducible frozen evidence

Baseline: `458294d5dd2712301973ccf472074c7c0b28c544`. Registration:
`d16a9df7` in
[the investigation](../../../research/permutation-product-probes/overlapping-return-union/).
Initial implementation/results: `692c5793`. Malformed-identity hardening and
final code/evidence: `dbcb62a8cd42ec6c70ed94c3ecd79b097a2d9fbe`.
The hardened result SHA-256 is
`f4d6b3faa9e34440db275c59a6c4ea0e916a93a13acb23162a7758672aa44bec`.
Both attempts remain recorded; no exactness failure occurred.

Run `python3 research/permutation-product-probes/overlapping-return-union/check.py`.
It prints a fresh report without changing evidence. An optional new output path
is created exclusively, refusing to overwrite any prior result.

- 16,812 exhaustive permutation/subset/labelling cases: all A/B masks through
  four rows, all empty/one-byte/two-byte source-word choices through three rows,
  and fixed varied labels at four rows.
- 1,000 seeded cases through 96 rows, with sparse original coordinates,
  arbitrary cycles, empty/multibyte source words and exact marked-row traversal.
- 6,090 accepted cases match direct return destinations, counts, words and
  repeated cycles; 11,722 cases correctly reject missing common-cycle coverage.
- Fifteen malformed-input fixtures reject; both four-row ambiguities and the
  no-expansion symbolic case pass; zero failures. Exactly a+b construction-edge
  visits hold for every accepted case.
- Final run: 0.516 CPU seconds, 29,632 KiB maximum RSS, inside the frozen
  180-second/256-MiB budget. These are budget observations, not timing comparisons.

## Integration validation

Independent integration inspection found that repeatedly restarting a Python
set iterator after deletions could rescan old buckets on many short cycles.
The coverage validator now makes one stable scan of input-map keys and skips
already visited rows. Each key is considered once and each edge is followed
once; this supports the stated linear expected hash-operation bound without
assuming constant-time iterator restarts. The mathematical operation is unchanged.

The appended `data/finite-linear-coverage.json` retains the same 16,812 exhaustive
and 1,000 seeded cases, 6,090 accepts, 11,722 coverage rejections, 15 malformed
fixtures and both counterexamples, with zero failures. It records the exact code
hashes and 0.478119 CPU seconds / 29,792 KiB RSS. Earlier raw evidence and frozen
rules remain intact; these resources are not comparative timings.
