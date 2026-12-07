# First-anchor stopping preserves returns, but can destroy interval compression

**Operation:** `absorbing-anchor-band-doubling`. **Disposition:** proved structural
operation with a finite falsifier and a tight all-row fragmentation obstruction.
No consumer benchmark, online speed record, decoder price or adoption is claimed.

This extends the contracts of [labelled composition](2026-12-01-labelled-band-composition.md)
and [sparse coordinates](2026-12-01-sparse-labelled-coordinates.md), read at
`ad5d4003aab95d05926a871748a2597140918b56`. Ordinary powers can split cycles and skip
anchors. The new operation stops each path at its first anchor; unlike an ordinary
power, the stopped map over **all** rows need not be bijective. Pointer doubling
itself is a standard technique; no novelty claim for that general algorithm is made.

## Contract

Input is a permutation `p` of original integer rows `[0,n)`, `n >= 1`, represented
by labelled translation intervals, a shared exact concatenation DAG for its finite
byte labels `L(x)`, and sorted disjoint anchor intervals defining `A`. Empty words,
empty/all anchors, fixed points and multiple cycles are allowed. Labels are emitted
at the source before each permutation step. No BWT-validity or single-cycle
assumption is used; mapping a decoder's emission orientation to this contract is
separate work.

Define the **positive** first hit `tau(x) = min {j >= 1: p^j(x) in A}`, or infinity
when the cycle misses `A`. At horizon `h`, retain:

- `s_h(x) = min(h, tau(x))`;
- destination `f_h(x) = p^s_h(x)(x)`;
- ordered word `L(x) ... L(p^(s_h(x)-1)(x))`;
- a hit bit recording `tau(x) <= h`.

The word length need not equal the step count: source words may be empty or contain
multiple bytes. Counts remain explicit. At a horizon at least `n`, hits are exact
first entry/return records; nonhits certify that this row's cycle has no anchor.
No word from such a nonhit is represented as a completed return.

Restricting the final map to `A` gives the original-coordinate labelled first-return
permutation. Each original cycle intersecting `A` keeps exactly its anchors in
cyclic order. Its return words concatenate to the original cycle's source words
once, beginning at the chosen anchor. Cycles disjoint from `A` give no return
query. An unanchored marked starting row can use its separate first-entry record;
a full decoder still owes its stopping/output-length rule and any final partial
word handling. An arbitrary powered map is not substituted for this return map.

## Stopped composition and its invariant

Initialise at `h=1` by splitting one-step image intervals at anchor membership
boundaries; the hit bit is whether `p(x)` lies in `A`, including a positive return
to the starting row. If the permutation has `B_p` bands and anchor membership has
`e` internal changes, the initial count is at most `min(n, B_p+e)` for canonical
anchor components. The implementation also accepts adjacent components and uses
the corresponding possibly redundant partition bound.

For a completed source interval, copy its record unchanged. For an unfinished
interval, compose its record with the horizon-`h` record at its destination,
concatenate words, add step counts and inherit the second record's hit bit. This
gives horizon `2h`:

- a first hit in the first `h` steps was already frozen;
- otherwise the first `h` steps reach `y=p^h(x)` without a hit, and the record at
  `y` contributes precisely the next hit or the next `h` steps;
- no anchor is skipped and no completed path is advanced again.

The completed map is generally noninjective. Nevertheless **unfinished images
are pairwise disjoint**: every unfinished row has advanced exactly `h` steps, so
its destination is the restriction of the bijection `p^h`. Its constant-displacement
intervals therefore have disjoint images, even when completed images overlap them
or each other. This is the crucial invariant; validating only the full stopped
map as a permutation would reject correct states.

Let a round have `B` source bands, `U` unfinished bands and `T=B-U` frozen bands.
Sort only unfinished images and sweep them against all source bands, skipping gaps
between images. Bucket pieces by their original source band to restore row order.
If `U>0`, at most `B-1` source boundaries can lie strictly inside these disjoint
images, so the number of new composed pieces obeys

`K <= min(n, U+B-1)` and `B_next = T+K <= min(n, 2B-1)`.

If `U=0`, copy the `B` records and stop. Thus `B_h <= min(n, 1+h(B_1-1))` at doubling
horizons; this is a count bound, not a compactness guarantee. At most
`ceil(log2 n)` doublings reach a sufficient horizon; an all-hit state may stop
earlier. Finite permutation cycles have length at most `n`, which proves both the
return completion and anchor-free classification at that horizon.

The reference accepts only a validated one-step permutation through `build`.
Internal `double` checks source coverage, image bounds, word identifiers, equal
unfinished horizons and disjoint unfinished images. Those geometric checks alone
do not prove an arbitrary supplied state semantically equals `p^h`; that invariant
is established inductively by the constructor.

## A tight obstruction: one return record can require n intermediate records

Take `p(x)=(x+1) mod n`, every label the same byte, and `A={0}`. The original
permutation has two translation bands for `n>1`; its required first-return table
has exactly **one** record, `0 -> 0`, with length `n`.

For `1 <= h < n`, rows `[0,n-h)` are unfinished and share displacement `h`.
Each of the remaining `h` rows has already reached `0`: its displacement is `-x`,
which differs at every adjacent row. Consequently even a semantically minimal
stopped table has exactly `h+1` bands. At `h >= n` every row maps to `0` with its
own displacement, giving exactly `n` bands. Equal source labels cannot remove
this growth; it is caused by the stopped destinations, not a poor word interner.
The upper bound above is attained until saturation.

The checker confirms `2,3,5,9,17,33,64` bands at horizons `1,2,4,8,16,32,64` for
`n=64`, while final restriction yields one anchor record. Its DAG retains 65 nodes
including the empty node, rather than expanding all entry words. Materialising all
entry words would write `n(n+1)/2` bytes in this family. DAG compression avoids
that particular byte explosion but does not remove the `n` destination records.

This refutes an output-sensitive compactness inference for **this all-row stopped
representation**. It is not a lower bound on constructing the sparse return map:
the rotation admits a direct one-record answer. A selective implementation that
materialises only necessary predecessor regions is a different, still unpriced
method. Deleting completed rows without replacing their later lookup service is
not valid: unfinished paths can arrive at them and require their stored suffix.

## What is paid

Per round the reference validates/sorts unfinished images and sweeps/buckets in
`O(B + U log U + K)` comparison/record work, plus expected dictionary-interning
work for at most `K` concatenations. It keeps current and next bands plus the
sorted-image list and buckets, `O(B+K)` record scratch. Across rounds, charge
`sum_t (B_t + U_t log U_t + K_t)`, not just the final sparse band count.
For n rows the resulting coarse worst-case bound is `O(n log^2 n)` comparison
work and `O(n log n)` retained DAG nodes; this is an upper bound, not a measured
implementation floor or a claim it is attained on every input.

A possible packed layout under `n < 2^32`, fewer than `2^32` word IDs and all step
and expanded-word lengths below `2^64` costs **29 bytes per band** before alignment:
two 32-bit endpoints, signed 64-bit displacement, 32-bit word ID, 64-bit step
count and a hit byte. A prior-style packed DAG costs 17 bytes per node plus literal
payload. These are field counts, not measured Python allocations. Charge every
retained intermediate DAG node, hash-table/index capacity, input/anchor storage,
record scratch, final restriction and any requested byte expansion. The reference
never calls `Words.expand` in its band constructor; only the independent oracle
and checker expand words. No transcript is hidden outside that ledger.

## Frozen evidence and use

The [question and finite budget](../../../research/permutation-product-probes/return-aware-band-doubling/registration.md)
were committed before implementation/data at `49d1bb59bd0a97803e04ae3b21aa083473191ccb`.
The [standalone checker](../../../research/permutation-product-probes/return-aware-band-doubling/check.py)
and [deterministic results](../../../research/permutation-product-probes/return-aware-band-doubling/finite.json)
cover:

- all **129,444** permutation/binary-label/anchor-mask cases through `n=5`, including
  empty and full anchor sets;
- **400** seeded cases through `n=64` with empty and multibyte source labels;
- **24** rotation families, including the tight obstruction and anchor-free cases;
- **2,135,497** row/round comparisons and **206,326** anchored-cycle coverage checks;
- **14** malformed input/state rejections. Zero failures.

The first successful run used 10.894 seconds and 12,288 KiB maximum process RSS
under the registered 300-second/512-MiB checker limit. These are execution-budget
observations, **not** constructor performance measurements. Reproduce with
`python3 research/permutation-product-probes/return-aware-band-doubling/check.py --check`.

This supplies the first-return semantics and active-image sweep needed to avoid
blindly applying the existing bijective composer to stopped paths. It also gives
an inexpensive adversarial guard for selective constructor work: check all-row
intermediate band count and retained DAG cost before assuming a small final return
table makes construction cheap. Existing constructor and composition investigations
may reuse it under their own scopes. No additional claim, hardware run, catalogue
entry or production dependency is created; all previous frozen verdicts stand.
