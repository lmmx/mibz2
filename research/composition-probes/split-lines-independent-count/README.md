# Split lines, counted again from the definitions

This is an independent validation of the [carry result](../origin-tiles/README.md#following-the-miss) in #3156 (`306c40e4`). That result states that when a change of spelling order is replayed from the old output, scanning each translated piece separately costs **ceil(n/64) + unaligned cuts** source-line visits. On III's 341 admitted 256-depth alternatives the totals were 4,795,365 lines and 16,545 extra visits, with 7–40 lines retained between visits.

**Result: reproduced exactly, row by row.** It was checked on the same 341 alternatives over 175 blocks, using a separately written observer. No timing, discovery cost or workstation run is involved.

## Why the identity holds

The pieces partition the old output [0, n) into intervals, and the n − 1 interior positions where the owning piece changes are the cuts. Old line L covers [64L, min(64L+64, n)). The number of pieces that meet line L is one plus the number of cuts strictly inside the line, that is, cuts p with p mod 64 ≠ 0 and ⌊p/64⌋ = L. A cut on a line boundary starts a new piece exactly where a new line starts, so it adds no visit. Summing over the ceil(n/64) lines gives visits = ceil(n/64) + #{cuts with p mod 64 ≠ 0}. This holds for any partition, including lines that meet several cuts and the partial tail line. The empirical question is therefore whether the partition is the stated correspondence and whether the counts were taken correctly.

## What was written independently

[indep.hpp](indep.hpp) was written from `Lap::trace` in `payload.hpp` at III's `5eb1f214`, not from `tiles.hpp` or `carry.hpp`. It is inserted at the same point in the unchanged verifier `viewproof.cpp`, the only shared code, because the verifier defines the alternatives. It is called for every alternative, not only those without exceptions.

- **Emission counts.** Each position's emission is derived from the step order alone: the difference between `before[]` at that position's step and at the next step. This is done separately in the old and new laps, and the two must be equal. Neither the tag field, its `>>18` count nor `Starts` is used.
- **Pieces.** Positions are walked in new step order. The new cursor must be contiguous and the bytes must be equal. Every old byte must be used exactly once, and the reconstruction must equal the new output. Pieces are the maximal runs that are consecutive in new order and contiguous in old coordinates.
- **Visits.** These are counted **directly**: the number of distinct owning pieces among each line's bytes, summed. Cuts are counted separately as changes of owner, split into aligned and unaligned.
- **Peak held.** A line is held after a visit while visits to it remain; the peak is the largest number held at once. This was computed by a separate walk, not the cache or the event sweep of #3156.
- **Coalesced visits.** This sensitivity count includes a visit only when the previous line visit was to a different line.

## Numbers

[result.txt](result.txt) and [rows](independent.tsv.gz). The columns are block, group, bytes, lines, pieces, visits, unaligned cuts, aligned cuts, peak, coalesced visits, exceptions and identity.

| | total | min | median | max |
|---|---:|---:|---:|---:|
| lines | 4,795,365 | 14,059 | 14,063 | 14,063 |
| pieces | 17,157 | 29 | 49 | 73 |
| visits | 4,811,910 | 14,088 | 14,111 | 14,135 |
| unaligned cuts | 16,545 | 26 | 48 | 72 |
| aligned cuts | 271 | 0 | 1 | 5 |
| peak held lines | — | 7 | 20 | 40 |

- All 341 rows equal `carried.tsv` on block, group, bytes, lines, visits, unaligned cuts and peak.
- Visits/lines is 1.003450 overall and 1.005120 at worst, with a 2,560-byte peak held payload; all three match.
- Pieces = 16,545 + 271 + 341, which agrees with the "median 49, range 29–73" passages in #3156.

**Coalesced visits equal visits in every alternative.** No piece ends on the same old line where the next piece in new order begins, so the count is not inflated by line visits that a scan would merge anyway.

## Limits

The audit confirms the counting and the identity for the **granted** correspondence. It does not test how that correspondence is discovered, its cost, cache behaviour, overwrite in place or new-output stores, which remain open as #3156 says. The peak is for this prescribed order with indivisible lines; it is not a minimum.

## Reproduce

From the repository root, with `corpora/wikidata.bz2` at SHA-256 `82f65ace…` and III's commit `5eb1f214` present, the toolchain is C++20, AVX2, PCLMUL, BMI2, libbz2 and Python 3.11+.

```sh
bash research/composition-probes/split-lines-independent-count/run.sh /absolute/new/directory
```

The run takes about 65 s. It rechecks the verifier's 341 original rows and compares every row with #3156. Separately, `bash research/composition-probes/origin-tiles/replay.sh /absolute/new/directory` reproduced all of #3156's ledgers and reports byte for byte on 13 December, in about 69 s.

The corpus was rebuilt from the `bench-data` windows with `python3 bench/wikidata.py build`, which needs `lbzip2`.
