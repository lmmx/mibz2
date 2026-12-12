# What the write cursor already knows

12 December 2026 · [Plan](PLAN.md) · [Constructor](ord.rs) · [Reader changes](adapt.py)

The [extra read](../subtract/README.md) can indeed be sequential. One can also halve how often it is issued on the pin, without looking first at the letters to be joined. The price moves to other work. **Reject this route of giving every row a full address and absorbing the next visit during link assignment.** Three different arrangements now agree on the practical failure. This is a change of research direction, not an impossibility result.

## Turn the table without reversing time

Use two orders S (chronological retained rows) and T (same rows stably sorted by last letter). An ordinary forward step for t in T goes from B(t) to Q(t) in S, carrying word W(t). A band contains a range of t with B(t) consecutive and W constant. Q is the selection by occurrence and final letter. At MTF time we can give each s the [local ordinal name](../backwards/README.md) for N(s) = Q⁻¹(s), with an additive per-letter bias determined later. In T the same forward step becomes

    p = N(B(t))  →  t   spelling W(t).

Begin at N(mark). Install a word at p whose low bits are t. To incorporate the **finished** outgoing step of the successor, the additional operand is now at t, independently of N. For a literal 16 ≤ a < 127, another literal b < 128 and d low bits, write

    E[p] = E[t] + ((128a) << d).

The addition adopts both the second address and the ordered pair, even when those consecutive addresses and characters are unrelated. Fall back to (a << d) + t if ineligible and use the ordinary word code in place of a on other bands. The new catalogue ranges from 2048 to 16255. Spare code 16383 is essential for the parallel stop tag at d=18. Our original 16384-entry trial correctly took the serial path on 46 blocks and was discarded before timing. Protect every t congruent modulo 512 to N(mark) by refusing the absorption there. This moves protection out of the storage alphabet too.

* **Ordinal order.** Use T order, start E with all bits set, and require E[t] < a << d. A selected operand was installed by a lower literal. Read chronological names consecutively within each band. Emit one scattered store at p.
* **Chronological order.** Put a band number in a sparse directory at each B start. Start s at zero and advance by the retrieved band's positive width. Each p is the next output cursor for the given chronological letter, incremented on use. Thus in the bucket for letter a the entire prefix before cursor[a] has already been written. In a literal band [l,h) consult only [l,clamp(cursor[a],l,h)), with the limit taken **once before that band**. Accept E[t] < 128 << d. There is no reset and no missing tag. All accessed positions are proved ready. An unconsulted t may become ready inside the band.

Either proof works for multiple cycles and before any tour. Because p→t is a permutation, only p can absorb t. When it does, its final tag makes it immune to being absorbed. Before it does, nobody can absorb an unfinished p. The absorptions are disjoint. The new induced row sequence preserves each marked cycle from any protected row. Slots for skipped rows can stay in place. Apply the [same coverage, safety, fallback and delivery tests](../subtract/README.md) on the new grid.

**A check on the input geometry.** On real bands the second test cannot consume a higher literal b, although its code rule permits it. In dense raw row coordinates both endpoints of a one-letter step start in F buckets given by their own outgoing letters. The successor's outgoing step must be installed earlier in S order to be ready. This implies b ≤ a. The tie is possible on part of the diagonal. Synthetic shuffled bands need not obey the geometry of F. The chronological test in the code only needs the ready prefix.

## Acquisition and physical consequences

[Independent checker](geometry.cpp), [totals](totals.txt), [rows](lines.csv), [audited admissions](audit.csv). The checker uses supplied [native bands](../couples/geometry.hpp) and reconstructs both mappings. It verifies the displacement, label, coverage and induced degree of every vertex including on [9,000 synthetic map trials](tiny.txt) with shuffled destination intervals and different protection grids. The exact retirement counts and marks agree with the Rust worker block by block. The Rust worker pays the [fused MTF log](../backwards/front.rs), integer tape, ordinary records, actual induction, dictionary and links. The chronological directory uses another 4m logical bytes, with only band starts written. It keeps full names for the mark and a common front. Both alternatives use a 276,352-byte logical second dictionary. Both install all 26,567,581 links per copy.

| Case | Extra reads | Lines of reads | Lines of names | Lines of stores | Absorbed | Equal letters |
|---|---:|---:|---:|---:|---:|---:|
| Ordinal | 21,667,899 | 1,463,838 | 2,177,317 | 15,170,338 | 6,954,196 | 0 |
| Chronological | 11,284,600 | 777,391 | 1,660,579 | 15,057,932 | 7,090,382 | 180,289 |

Line figures are **successive line changes plus first** for each stream separately with 64-byte aligned bases. They say nothing direct about miss rates. The cheap prefix test ignores 84,108 additional ready positions during the bands. The earlier forward table had 9,883,232 changes for the extra reads with its slightly different rule. Here the irregularity is conspicuous on stores.

## Whole decoder

[Exact delivery](cert.txt) at one, three and nine workers, 1,724 ×4 boundaries, every byte, no pool fallback. [Altered inputs](altered.txt), [generated tests](exercise.txt), including eight extra admissions and 224 alterations on them. The overflow-checked versions of both active alternatives used the intended segmented writer on all 233 large blocks. No claim for untested streams. The same archived pool, rustc, flags, pinned data, ordered fold and limitations as [the preceding trial](../subtract/README.md). Raw and cursor pay the respective ordinal and chronological setup with pairing disabled. [Measurements](time.csv) · [Paired results and CPU](paired.txt).

| Workers | Tour ms | Raw ms | Cursor ms | Ordinal ms | Chronological ms | Ordinal / tour | Chronological / tour | Ordinal / raw | Chronological / cursor |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 3 | 866.20 | 936.67 | 928.39 | 917.27 | 960.17 | 1.0722 | 1.0998 | .9998 | 1.0372 |
| 1 | 1886.67 | 2116.65 | 2117.09 | 2241.31 | 2111.54 | 1.1446 | 1.1608 | 1.0909 | .9790 |
| 9 | 912.11 | 945.69 | 1073.11 | 942.98 | 978.33 | 1.0941 | 1.1595 | .9742 | 1.0235 |

Ten balanced wall pairs per condition. Wide ranges on the shared Xeon VM. Both active programs also lose by paired median CPU to the tour in all six conditions. Pairing itself can now be close to free. Acquiring an order in which it becomes cheap more than pays back the visits it saves. No i9 result. I will next investigate whether one action can close a *different* obligation while leaving an economical object to deliver, without reordering every singleton assignment to accommodate it.

Reproduce with `bash research/synthesis/chronological/replay.sh "$scratch" "$data"` with absolute directories after [fixture recovery](../diagonal/replay.sh), on x86-64 and rustc 1.99.1. For fresh timings run `python3 research/synthesis/chronological/price.py "$scratch" "$data" > "$scratch/t.csv"`, then pass just that CSV to price.py.
