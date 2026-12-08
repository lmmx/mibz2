# In-block cut and glue as a species identity, and its ceiling on the destination

Investigation `grothendieckian-synthesis--in-block-cut-glue-species` (mechanism
`in-block-cut-glue-ceiling`). It draws on the cut-cocycle decoder
(`db9d32c5:research/synthesis/cut-cocycle-decoder/`, PR #2774) and owns this folder only.

## Protocol (frozen before the checker ran)

### 1. Question

The cut-cocycle decoder showed that any first-return cut carries RLE1 and the block CRC at
`O(1)` per piece plus a short head, and that *placement*, the walk's own order of pieces, is the
remaining cross-piece obstruction. Here the walk's split and rejoin are put in species form:

- pointing a cycle cuts it into a list, `C' = L`;
- the chain rule reads the shipped one-mark decode, `(E∘C)' = (E'∘C)·C' = E(C)·L`;
- the cancellation `L·(1−X) = 1` gives the two-sort identity
  `C(X+T) = C(X) + C(T·L(X))`, hence `S(X+T) = S(X)·E(C(T·L(X)))` for permutations `S = E∘C`.

Does this identity, valued in the cut-cocycle's summary monoid, give an exact `k`-lane split
and rejoin of a block's walk for every permutation the format can produce, including the
multi-cycle (periodic or corrupt) blocks where the walk from `origPtr` repeats a shorter cycle?
And what is the most such a construction can move on the destination cell (Wikidata ×4, i9,
8 workers), given the measured stage shares and where in-block parallelism can reach the
critical path at all?

### 2. Inputs (pinned)

- Cut-cocycle decoder, PR #2774 at `db9d32c5686e75946a4498b2cf8e6559d6f809ee`: RLE1/CRC over
  any cut (cited, not re-proved here).
- The zero-copy floor, `docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/README.md`
  (evidence `cc8ba137`): per-part walls at 1 and 8 workers on Wikidata ×4, 932 blocks.
- Interval-cut consumer replication on the i9, `research/synthesis/interval-cut-consumer-i9/README.md`:
  932 blocks; summed worker walk.
- Destination: 83.88 ms for 838,800,784 bytes (`frontier/claims/grothendieckian-synthesis.toml`).
- `src/bwt.rs` walk semantics: `n` steps of `T` from `origPtr`; the backward route's
  `repeat_cycle` makes a short cycle's repetition exact.

### 3. Checks (`check.py`, standard library only, writes `report.txt` byte for byte)

1. **Identity, coefficientwise.** For `n ≤ 7` and every `k ≤ n`, the number of permutations of
   `[n]` with a marked `k`-set equals the coefficient of `x^(n−k) t^k / ((n−k)! k!)` in
   `exp(C(x) + C(t·L(x)))`, computed independently by series arithmetic over the rationals.
2. **Identity, bijectively.** For `n ≤ 6`, every permutation with every marked set decomposes
   into (unmarked cycles, induced permutation on the marks, one list per mark) and recomposes to
   itself; the map is injective, and its image count matches check 1.
3. **Rejoin is the walk.** For every permutation of `[n]`, `n ≤ 7`, every `origPtr`, every kept
   set containing `origPtr`, and a fixed labelling of positions by bytes, the glued output
   (pieces read in the induced order from `origPtr`'s piece, the cycle word repeated and cut to
   `n`) equals the serial `n`-step walk byte for byte. Seeded random tests on real BWTs of
   random and periodic strings up to `n = 4096`, `k ≤ 64`.
4. **Placement from lengths.** Piece offsets are the prefix sums of piece lengths in the induced
   order, so each lane can write in place once the `k` lengths are known; the CRC of the whole
   equals the composition of zero-seeded piece CRCs by shifts (CRC-32/BZIP2), on the same
   seeded cases.

### 4. Ceiling (paper estimate from the pinned measurements; no new timing)

In-block parallelism removes span within one block. On a stream of `B ≫ W` blocks it reaches the
wall only through blocks on the critical path: the last block after the serial scan finishes
(scan-bound) or the last finishing block (worker-bound). The bound used is
`Δ ≤ d · (E + R) · (1 − 1/k)` per block on the critical path, where `E`, `R` are the per-block
emission (walk and spelling) and RLE1/CRC/output costs at one worker, `k ≤ W` and `d` the number
of such blocks (one, argued below).

**Decision rule (frozen):** if `Δ` is below 2% of the destination wall (1.68 ms), no engineering
probe is opened on the destination cell, and the construction is placed where blocks are fewer
than workers. Otherwise a probe is specified with its budget.

### 5. Standing

Checks 1–4 establish the construction exactly in bounded ranges. The ceiling is an estimate by
proportion from cited measurements, not a measurement.

---

## Investigation log

The protocol was committed at `31c4962f` before the checker ran. One edit was made to make it
run (a garbled expression for the induced permutation's cycle count in check 2, replaced by the
intended `len(cycles(_relabel(induced)))`); no check, range or threshold changed. All checks
passed on the first complete run. `python3 -I check.py > report.txt` reproduces
[report.txt](report.txt) byte for byte in about 13 s, standard library only.

## Results

### 1. The identity (proved; checks 1 and 2)

Let `X` be the sort of rows and `T` the sort of kept rows. A cycle of rows either contains no kept
row, or its kept rows cut it into a cyclic sequence of pieces, each a kept row followed by a
(possibly empty) list of free rows. That is the two-sort species identity

`C(X + T) = C(X) + C(T·L(X))`,

and, taking sets of cycles, `S(X + T) = S(X) · E(C(T·L(X)))` for permutations `S = E∘C`. At the
level of series it is the cancellation law: `1 − x − t = (1 − x)(1 − t·L(x))` because
`L(x)(1 − x) = 1`, so `log 1/(1−x−t) = log 1/(1−x) + log 1/(1 − t·L(x))`. The two named special
cases are the derivative and the chain rule: one mark gives `C' = L` (a cycle with a hole is a
list) and `(E∘C)' = E(C)·L`, which is the shipped decode — mark `origPtr`, walk its list, and
never touch the cycles without a mark.

Read as a decoder, the three factors are three jobs:

| factor | decoder object | who computes it |
|---|---|---|
| `L(X)` under each `T` | a lane: the walk from one kept row to its first return | each lane, independently |
| `C(T·—)` skeleton | the induced (first-return) permutation on the `k` kept rows | the glue, `O(k)` |
| `E(C(X))` | cycles with no kept row | nobody; never walked |

Check 1 confirms the series coefficientwise up to total size 7. Check 2 confirms the bijection
(decompose, recompose, injectivity) for every permutation of up to 6 rows and every marked set,
and the refined count by (cycles without marks, cycles of the induced permutation) against the
`u^p v^q` coefficients of `exp(u·C(x) + v·C(t·L(x)))`: 148 cells, no mismatch.

### 2. Rejoin is the walk, for every permutation (checked; check 3)

The rejoin reads the pieces in induced order starting from `origPtr`'s piece. When the induced
order returns to `origPtr` after `m` bytes, the walk's cycle word `w` is complete, and the output
is `w` repeated and cut to `n`. This is the only place a block's cycle structure enters: a
periodic block (`w^p`, `m = n/p`) and a malformed one (any `m < n`) are both the same rule,
which is the decoder's `repeat_cycle`. Pieces from kept rows on other cycles are computed and
discarded; they belong to the `E(C(X))`-like part of the marked structure and cost only wasted
lane work.

Check 3 is exhaustive over every permutation of up to 7 rows, every `origPtr` and every kept set
containing it: 2,406,609 cases, 2,058,868 of them on multi-cycle permutations, no mismatch. On
240 seeded real BWTs (random, periodic and text-like, up to 4,096 bytes, up to 64 lanes, 80 with
`origPtr`'s cycle shorter than `n`) the glued output equals the text.

### 3. Placement and CRC (checked; check 4)

Placement needs only the `k` piece lengths: offsets are their prefix sums in induced order, so
each lane can write its bytes in place as soon as the `k` lengths are known. The block CRC is the
composition of the lanes' zero-seeded CRCs by one shift `x^(8ℓ) mod P` per piece, and the
repetition `w^q` composes by doubling in `O(log q)` shifts. With the cut-cocycle decoder (#2774),
which carries RLE1 across any first-return cut at `O(1)` per piece plus its head, every serial
dependency between lanes is now a fold over `k` summaries. Check 4 passes on the same 240 blocks.

What the identity does *not* remove is the length dependency: a lane learns its length only by
walking. So the in-place write is either a second pass, or the lanes write to staging and copy
(moved work, which an earlier measurement found below resolution when L2-hot:
`frontier/dead-ends.tsv`, NO-PLACEMENT-HEADROOM).

### 4. Lane balance: the span is the longest piece (census; report)

With kept rows placed without knowledge of the cycle, the cut points fall at uniform positions
on `w`, and the span is the longest piece. For `k` uniform cuts its expectation is
`H_k/k · n` (the longest spacing), not `n/k`: about 0.34 at `k = 8` and 0.21 at `k = 16`. The
seeded census reads 0.204 at `k = 8` and 0.191 at `k = 16` on one 4,096-byte block. Balance needs
either many more pieces than lanes (pieces dealt by longest-first, so span tends to `n/W` plus
one piece), or kept rows chosen by walk distance, which needs the walk. This is the same
arithmetic as the shipped four-lane walk's 3.153 of 4 effective lanes from sixteen free rows.

### 5. Ceiling on the destination cell (estimate by proportion; frozen rule applied)

In-block splitting does not reduce work (it adds the glue and discarded pieces), so on a stream
of `B = 932` blocks it cannot raise throughput in either regime: scan-bound now, worker-bound
once the scan is pooled. It reaches the wall only through the drain, the time from the last
block's hand-off to its completion. That is at most one block's worker time, and of that only
the walk (emission) and the RLE1/CRC finish are split by this construction: the Huffman scan,
construction and MTF/RLE2 are not.

From the zero-copy floor (evidence `cc8ba137`, 1 worker, every other part free, less the 5.8 ms
plumbing), per block:

| part | 1-worker wall | per block |
|---|---|---|
| shipped decode | 1,343 ms | 1.441 ms |
| emission, walk and spelling (`E`) | 694.2 − 5.8 ms | 0.739 ms |
| RLE1/CRC/output (`R`) | about 66 ms | 0.071 ms |

`Δ ≤ (E + R)·(1 − 1/W) = 0.810 × 7/8 = 0.709 ms` at `W = 8` with perfect balance; with uniform
cuts and `k = 8`, `(E + R)·(1 − H_8/8) = 0.53 ms`. Against the shipped 194.6 ms at 8 workers that
is at most 0.36%; against the destination's 83.88 ms, at most 0.85%. Even removing the whole drain
(1.441 ms) would be 1.7% of the destination. The emission figure is an overestimate (its store
was read cold in that arm), which only lowers `Δ`.

**Verdict (frozen rule): `Δ` = 0.71 ms < 1.68 ms (2% of the destination). No engineering probe
is opened on the destination cell.**

## Placement

- The construction is exact and complete for any permutation, any `origPtr` and any kept set.
  Composed with the cut-cocycle decoder, every cross-lane dependency is an `O(k)` fold; only the
  lengths-before-writing dependency remains, and the species identity says why: the outer
  `C(T·—)` is a structure on the lanes' *results*, so its prefix sums cannot be known before the
  lanes run.
- Where it applies: fewer blocks than workers (single-block and small files, a stream's tail when
  the drain is long relative to the wall), and any delivery that keeps output in pieces, where
  placement disappears. On the Wikidata ×4 destination it is bounded at under 1% of the wall.
- The chain rule also places the stages it does not split. Under a hole, the outer context of a
  Huffman piece carries the symbol index mod 50 (the selector), which never resynchronises
  (`frontier/dead-ends.tsv`, within-block parallel Huffman STOP); the context of an MTF piece is
  an alphabet permutation (`frontier/deltas/2026-12-02-mtf-symbolic-chunks.md`). Neither factors
  through a finite tag with counters, unlike RLE1, so neither admits this rejoin at `O(1)` per
  piece.

## Files

- `check.py`: the checker (reference decompose/recompose, lanes, glue, placement, CRC by shifts,
  BWT with bzip2's `cftab` construction of `Psi`).
- `report.txt`: its output.
