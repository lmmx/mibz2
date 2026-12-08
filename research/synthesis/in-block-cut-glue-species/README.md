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
