# G2 labelled constructor: frozen exploration contract

Claim: permutation-constructor-golf--rauzy-g2-labelled-constructor.
Frozen before execution or timing, 8 December 2026. Base master 3f3d60c5;
schedule source cf4f1e83b840c42bca090fcd63150dde575bfc9b (#2898).

Question: can the eight-slot g2 schedule construct an executable labelled grammar
and preserve an arbitrary marked row, with exact inverse-BWT bytes? The existing
simulator tracks lengths only. This prototype adds immutable binary grammar rules,
marker transport, and a real consumer; selection and mutation remain sequential
within each logical tick. It establishes a paid executable reference, not SIMD
speedup. No production, queue, unsafe, or root dependency changes.

Closest prior: #933's free-first constructor on Open's auxiliary exchange was
slower despite fewer steps; the full run exchange and g2's disjoint ready-pool
ordering are distinct. The SLP-emission and interleaving STOPs in that census stay
closed. No adoption or claim of novelty for concatenation grammars is intended.

Input: a nonempty byte column, primary index below length, and lanes 1 or 8.
Output: exactly bwt::build + bwt::walk, including periodic and multicycle columns.
Invalid empty columns, out-of-range primary indices and zero lanes return errors.
Grammar words follow LF, B then A at each corner. Transport the marked row and
its offset when A's domain is removed; emit the inverse direction at termination.

Budget: one finite session, at most 90 minutes implementation/repair, and 15
CPU-minutes tests/screens. First establish exactness on all binary columns to 10,
ternary to 7, every primary and lanes 1/8; deterministic larger edge cases and
available checked-in compressed guards. No required Wikidata claim when corpus
is unavailable. Then a five-repeat alternating diagnostic on the available
corpora against scalar g2 and shipped OpenCells, reporting construction,
consumption, complete paid cost and peak RSS/representation capacity. Acquisition
and scanner/MTF are outside C+E and explicitly reported as such. Timing comparisons
are exploratory VM results; no target-machine or production acceptance claim.

Success: runnable exact constructor and reproducible paid observations. A speed
claim needs complete g2-8 C+E below scalar g2 in every measured repeat; otherwise
no speedup established. Stop after this reference and its concrete bottleneck are
recorded, or a scoped correctness obstruction. Do not optimize to retry a verdict.
