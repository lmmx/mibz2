# Charging the two clocks to a real decoder

12 December 2026 · [Protocol](STATE.md) · [Kernel](levels.rs) · [Integration](patch.py) · [Trials](paid.csv)

This experiment tests one *consequence* of the [section construction](../levels/README.md). Stop the construction at the existing exterior, withhold its queues, and see what it costs to acquire, order and spell the bands **together**. The compiled kernel can in fact substitute for native induction, directly on the unsorted strips which the production reader already collects. It fails the physical screen.

## Contract at the substitution

Use an unmodified source archive and a second copy patched before the image-order construction, only in the induced queued case. All work up to that point is common. This version specializes the compiler to a twice-coarsened width scale, merging all selected widths below 64. A primary can leave a selected fragment of width one. The compiler sees the first pass's existing absolute L coordinate and within-byte F coordinate, so on each clock it stores a debt per level h, zero initially. For an event of level h at absolute a with width w,

    emit a − debt[h]
    set debt[h] = a + w
    add w to debts of all lower levels

Since the last h-event, exactly the widths of later-executing events and the exterior remain uncounted by that debt. Apply separately for L and the relevant letter. This computes the two skips including trailing mass, with no large sort. The input to the compiler is the strip table, **not** the tape of entropy symbols used in the other experiment.

A side of a live band uses a 64-bit handle with two 14-bit indices, a direction, a 20-bit width and a 15-bit word name. Allocate another such pair on a split, keep the concatenated product name on the two surviving ends of each join. Short words of up to 16 bytes are formed immediately. Longer ones have a pair of operand indices in the same slot until required as an actual final spelling. At the end the L order gives the retained ordinals by summation. The letter lists in forward order give the packed bands ready for native wiring. Sum width times length and check both orders' masses. Abandon a hidden cycle, cap or accounting failure while the native unsorted records remain intact. All other steps including lane selection, cycle semantics, RLE1, CRC and in-order lending belong to the original program. Safe Rust throughout the addition. This is a research archive without a production review.

## Observations

Every large block in the diagnostic accepted, none of the 198 small ones entered the new construction. [Audit sorted as a multiset](audit.csv) matches the independent native (n,retained,bands) multiset. Across those 233 blocks, 755,021 actions, 1,055,411 products, 827,858 bands, 1,883,269 handle pairs allocated in total, 9,420,175 long spelling bytes. The maxima are 5,264 actions, 7,737 products, 6,788 bands, 14,525 handle pairs and 67,694 spelling bytes. Literal entries plus all product entries must remain addressable during evaluation even if the final consumer will never request most of them.

Unmodified, instrumented and release versions each agree bytewise with the bzip2 reference at x1. [Separate certification](certify.txt) of the release trial checks all 1,724 blocks, 838,800,784 bytes and absence of pool fallback for each worker count on x4. Pool fallback is separate from declining the new induction. [Additional tests](robust.txt) agree on 37 valid cases, their concatenation and 225 altered streams, including 222 error reports. These are samples, with normal fallback available.

| Workers | Median trial / Open | Paired ratios in order after warmup |
|---:|---:|---|
| 1 | 1.014 | 1.001, 1.014, 1.082 |
| 3 | 1.141 | 1.141, 0.536, 1.189 |
| 9 | 1.038 | 0.955, 1.038, 1.112 |

On this Xeon VM with a four-core quota timing is noisy, especially the 1,413 ms control at three workers. Kept every sample. The predefined median rule rejects this implementation at three. No i9 inference.

Inclusive Callgrind 3.24 counts at x1 in the verify driver with writing and a three-worker pool. Indentation and call boundaries can differ. The supported CPU features under Valgrind can change the RLE1 path.

| Instructions | [Open](open.ir) | [Trial](trial.ir) |
|---|---:|---:|
| Native induction or two clocks | 678,221,257 | 625,766,767 |
| Walk | 935,867,277 | 935,955,056 |
| All of invert_runs | 2,359,181,301 | 2,305,708,681 |
| Program | 3,812,770,783 | 3,759,256,125 |

This is why the C++ reference builder's 479M against a historical 668M could not be credited as a large saving. Even here the induction cost is a little lower in instructions. The compressed input, first pass, exterior and lane expenses persist almost exactly. Counting joins falls far short of pricing their implementation. A structural change would need to remove several of these expenses at once.

## Replay

Use a scratch directory w for the archive and data from [fixture recovery](../diagonal/replay.sh). Run here with both paths absolute, using rustc 1.99.1. The last loop is a separate optional instruction screen.

~~~sh
bash build.sh "$w"
python3 measure.py "$w" "$data" trial
python3 tally.py "$w/trial.log" > "$w/audit.csv"
cmp audit.csv "$w/audit.csv"
bash ../diagonal/certify.sh "$w" "$data"
python3 ../diagonal/robust.py "$w/open" "$w/trial"
cd "$w"
for arm in trial open
do
  valgrind --tool=callgrind --callgrind-out-file="$arm.cg" "./$arm" "$data/wiki.bz2" verify "$arm.b"
  cmp "$arm.b" gold
  callgrind_annotate --inclusive=yes --auto=no "$arm.cg" | head -75
done
~~~
