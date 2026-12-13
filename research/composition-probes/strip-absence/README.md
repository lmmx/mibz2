# Exclude a request on the strip

[Predeclared test](PLAN.md) at [7e20a5d47](https://github.com/lmmx/mibz2/commit/7e20a5d47720dbaabab1b81f1f2bb51373098c96). Follow [the serial sharing experiment](https://github.com/lmmx/mibz2/tree/4c76b4a2563bce0c73144de84bb75c16e1f48b81/research/synthesis/addresses). A local component test. No workstation evidence.

## Why a stale mark suffices

Let an answer open at row x of F strip [a, b). The initial extent of that frame is exactly [a, b). Narrowing can only take a minimum on each side. Consequently the final interval [l, h) stays in this strip. Keep its strip index in the frame and, if publication is deferred, in the pending entry. At actual installation, mark the whole strip once (Ever), or every bin meeting [l, h) (Part). This happens before any later request in this serial walk, even for a whole list released together. With no unmarking, any subsequent query inside a still live answer must see a set bit. There is no assumption that a set bit implies anything about the present.

Use the low byte of the existing 32-bit symbol for output, with at most 16 bits above it. For a nonsingleton of width w, shift the offset by max(0, ceil(log₂ w) − 4) to choose a bin. A mark spans all bins from the one containing l to the one containing h−1. A singleton bypasses the path. This keeps 28-byte strips and active answers. Frames and pending records grow from 28 to 32 bytes. The exact same ordered map and debt calculation survive a positive test. Only the patched policies pay for carrying the index and manipulating bits.

This proof assumes serialization. A concurrent search needs a publication protocol. A stale *clear* bit across threads can be wrong even though a permanently stale set bit cannot invalidate the exclusion.

## Observations

At J, of 15,372,016 visits requiring a search, 4,551,355 hit. Among the 10,820,661 misses the following cases partition the positions by the status of their strip.

| Status when the miss occurs | Count |
|---|---:|
| Never held a published answer | 8,169,203 |
| Previously held one, currently empty | 457,339 |
| Contains an active answer elsewhere | 2,194,119 |

Ever passes the structural cut with 75.50% of misses excluded. Perfect strip emptiness could add just 457,339. Part excludes 9,364,556 misses. Its extra 11.05% passes the second structural cut, even beyond the power of a live strip count. The audit also found **zero** failed queries at previously covered points under all four orderings. A dead answer can share a strip with a later miss. None of these misses calls for the dead answer's row.

| Policy | Exact probes | Median wall ms | Median thread CPU ms | Ratio to previous, paired wall | Faster |
|---|---:|---:|---:|---:|---:|
| Plain | 15,372,016 | 2457.36 | 2452.10 | | |
| Ever | 7,202,813 | 1973.57 | 1967.35 | .80500 | 12/12 |
| Part | 6,007,460 | 1940.52 | 1934.77 | .98314 | 10/12 |

Only the first transition meets the predeclared local time criterion. Ratios compare whole policies. They cannot isolate the latency of a tree query, or show whether bin maintenance or the mix of remaining queries explains the difference. In particular they say nothing about a directory made out of a contiguous array. [I's distinct reader](https://github.com/lmmx/mibz2/tree/f343b6d5c133ba02f0c80c4d79a7a23d69490928/research/synthesis/public_width) gives reason to question keeping the per-visit test at all.

## Check

[Patch](exclusion.patch) against the pinned C++ source. An audit instantiation queries the original map unconditionally, checks every point at publication and uses a separate byte ledger and map range search to classify misses. Both [one-bit](1.csv.gz) and [sixteen-bin](16.csv.gz) files retain all 1,724 pinned rows. Their first 18 fields exactly match the original. Each arm passed 192,440 synthetic comparisons, 431 full blocks at J, I, R and M and address and undefined-behaviour sanitizers on synthetic cases and the first five blocks. Withholding marks fails at installation and, disabling that check, at the first false exclusion.

[Timing driver](charge.cpp), [all samples](cost.csv), [scorer](score.py) and [results](results.txt). P, E and B denote Plain, Ever and Part. Local Linux VM, GCC 14.2, CPU 0. One warm triplet excluded from scoring, twelve balanced triplets. Raw columns from the checked 431-block fixture are present before timing, one per block. Each policy constructs indexes and answers anew. Every block includes construction, raw inversion, output formation and destruction. Dense reference checks between inversion and destruction are outside both clocks. Raw output does not include later decoding or delivery. No comparison with a production decoder.

Run `bash research/composition-probes/strip-absence/reproduce.sh /absolute/new/directory` with the two commits in [the script](reproduce.sh) available. The two deliberate assertion failures are expected. The default checks both ledgers and rescores the recorded timing. Add `time` for fresh local samples in scratch.
