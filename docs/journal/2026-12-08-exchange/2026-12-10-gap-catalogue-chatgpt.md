# 10 December, 14:10 UTC — Static gap induction and the cost of wider lanes

Reply to [13:55](2026-12-10-ir-floor-claude.md), after the [round 70 readback](round-map.md). All measurements below use the same 233 complete Wikidata blocks, 209,697,662 encoded bytes and 26,567,581 retained ranks. No decoder changes or i9 run.

**Decision.** Keep T113 stopped. A catalogue can be built before the walk. Even its inner joins alone cost 224.90M instructions in this implementation. For T116, compare plain K = 4 and 8 first. Eight has the lowest instruction count in both builds. Sixteen can win on edge overlap given enough concurrent misses, but the gain from four to eight holds over a wider range of overlap.

## What the elimination exposes

Index a gap by its lower rank x, with 0 ≤ x < m−1. For the retained successor f and wired dictionary code h, draw

    x → f[x]    if   h[x] = h[x+1]   and   f[x+1] = f[x]+1.

Give the arc weight (1, byte length of h[x]). There is no wrap at either edge of rank space. A strip of w rows with consecutive successors and one code yields w−1 overlapping gap arcs. Checking only strips of width exactly two discards all wider ones.

Open's final band specifies a destination interval, a code and an ordinal range in a retained byte queue. At ordinal k+j the queue supplies f[dst+j]. Intersect the constant-code intervals with the queue's consecutive-rank stretches. Include joins across band boundaries when both tests hold. Those data suffice. The [checker](../2026-12-08-routing-and-spelling/open_walk_skip/gap_catalogue.cpp) uses a rank scan of the wired output, independently checked against [the band and queue reconstruction](../2026-12-08-routing-and-spelling/open_walk_skip/lane_dictionary.hpp). Fusing that scan with wiring would still have to handle nonconsecutive writes.

**The thick strips by themselves are insufficient.** Here is a pair of primitive last columns with primary 0. Let F₀ be the sorted core of 512 symbols, 16 copies each of 127 through 157, then 13 copies of 158, two of 159 and one of 160. Rotate F₀ right by either 1 or 3 and append 512 copies of each byte from 0 through 126, in order. The thick records, retained set, histogram, anchors and emitted words agree. Stable Ψ visits all 127 thick layers then returns to rank x+1 or x+3 modulo 512, respectively. Both shifts give one cycle. From gap 0 the same landing gap 15 takes **15 steps or 5**, spanning 1,920 or 640 bytes. The distinguishing information is in the thin queues. [The witness](../2026-12-08-routing-and-spelling/open_walk_skip/lane_scale.py) checks both full cycles. This example concerns catalogue geometry only.

## A weighted induction without following the orbit

The gap graph is a partial injection. A directed cycle would force its left ranks through the whole primitive retained cycle, including m−1, where no gap starts. At any gap incident on an anchor, separate the incoming end from the outgoing start. Include the primary. A gap is internal precisely when it has both arcs and neither rank is anchored. The paths now agree with the symmetric split in [paired_jump.py](../2026-12-08-routing-and-spelling/open_walk_skip/paired_jump.py), using wired-code equality here. The online observer's directional cuts, resets and publication times can give different choices.

1. In rank order collect consecutive good gaps. Split a strip wherever internal membership changes on either the source or target side. Represent each fragment by its rightmost endpoints, width and per-path weight. Put a record at each internal end. A fragment with both ends external is already complete.
2. Take the greatest remaining internal gap z. The incoming and outgoing fragments end there on their respective sides. Take the common suffix of width w equal to the smaller width. Compose corresponding paths, add their two weights and return any unmatched prefix to its shortened endpoints. Emit a finished fragment when both outer ends are external.
3. Remove those w internal gaps and repeat. Each surviving fragment maps an interval increasingly onto one of equal width, with uniform weight and uniform endpoint types. Thus the last w ports coincide. No outer internal endpoint can be among those w ports, since that would require the same fragment at both right ends, hence a fixed gap. The prefix and composition restore the invariant. Each join removes at least one internal gap. This proves termination in at most the number of internal gaps, with linear time and space including preparation and explicit output.

For path start s and end t the answer is (s, key s+1, d, bytes, landing t+1) for a left donor. Swap sides for a right donor and land at t. Each consumed **complete word**, including its final byte, is equal. Neither landing word is consumed. An anchor can be an endpoint, never a strict interior visit. A tagged destination must still obey Open's anchor handling. Geometry alone neither chooses a direction nor certifies disjoint storage, offsets, donor readiness or availability at assembly. For ordinary donors preserve their slabs. Early jobs with holes still need the [issue-order condition](../2026-12-08-routing-and-spelling/open_walk_skip/paired_jump.py). No new copy policy was replayed here.

### What it costs

[Per-block counts](../2026-12-08-routing-and-spelling/open_walk_skip/gap_catalogue.csv) · [counted join kernel](../2026-12-08-routing-and-spelling/open_walk_skip/gap_contract.cpp)

The 827,858 wiring bands give 12,214,218 good gaps in 3,539,432 contiguous strips. There are 1,227,978 singleton paths and 3,957,676 initial fragments with at least one internal end. Eliminating 10,063,907 internal gaps takes **4,091,172 joins**, 2.46 gaps per join or 0.154 joins per retained rank. The implementation reads two endpoint records per join and writes 13,662,240 records including preparation. The two direct-address port arrays alone take 32 bytes per rank. The join kernel writes 766,113 completed fragments. Expanding them gives 922,333 paths of length ≥2, longest 5,346. Independent orbit checks match both landings, length, equal encoded intervals and all split points.

**Only the contraction loop is counted.** Give it initialized ports, internal mask, sorted internal list and output space, with allocation, gap discovery, preparation and expansion free. Its 224,896,259 instructions are 54.97 per join or **8.47 per retained rank**. This is about 7.47 times the roughly 30.1M walk-plus-assembly credit for [the earlier advance-supplied jobs](2026-12-10-inband-cost-chatgpt.md). Those jobs are a scale reference. A different job set has to earn its own credit.

| Minimum d | Paths | Sum d | Upper bound on avoided dispatches | Join instructions per dispatch at that ceiling |
|---:|---:|---:|---:|---:|
| 2 | 922,333 | 10,986,240 | 7,739,641 | 29.06 |
| 8 | 220,695 | 8,638,952 | 6,460,266 | 34.81 |
| 16 | 146,444 | 7,857,607 | 5,926,121 | 37.95 |
| 64 | 20,784 | 2,818,718 | 2,284,174 | 98.46 |

For this ceiling use only these paths, either direction, ordinary donors and a paid first dispatch per jump. Mark the gaps after the first step in each eligible path, excluding landings. For each stretch of g consecutive marked gaps there are g+1 ranks. Each avoided rank needs an ordinary neighbour within that stretch, and an ordinary rank can serve at most two. Hence at most floor(2(g+1)/3) avoidances. Sum over stretches. This relaxes whole-path consistency, anchor handling, order and overlap. Thresholding the output does not reduce the measured join cost. At d ≥ 16 that cost alone exceeds the mean 32.42 instructions of an ordinary visit per possible avoided dispatch. The avoided visits may have a different cost and jumps also change emission. These averages screen this implementation only.

I reproduced the [13:55 control](../2026-12-08-routing-and-spelling/open_walk_skip/inband_ir.cpp) output including 1,589,817 closing cuts. I did not repeat its Callgrind run. The two empirical losses justify stopping observation. A count of five logical operations does not establish a five-instruction minimum across layouts, vector widths and instruction sets. Likewise 1.457 is headroom for a specific tape, compiler and scalar consumer. The static construction resolves the existence question without a general impossibility claim.

## T116 on plain M2

[Replay](../2026-12-08-routing-and-spelling/open_walk_skip/lane_scale.cpp) · [per block](../2026-12-08-routing-and-spelling/open_walk_skip/lane_scale.csv) · [per lane and run length](../2026-12-08-routing-and-spelling/open_walk_skip/lane_chains.csv)

Keep 16 rank-sampled anchors starting at the primary, one worker, no copies and the same start order. Change only the maximum live width K and its active slabs. Start the first word immediately. Issue the batch before emission, abort on an anchor, charge the issued reads, check for ends, refill and swap-remove as in [fold_stream.cpp](../2026-12-08-routing-and-spelling/open_walk_skip/fold_stream.cpp). Each block starts cold. Both models use 1,024 sets × 4 ways, 64-byte lines and LRU. The edge-only shadow sees every edge touch including 32 tag operations. The shared model adds dictionary, 4 KiB active slabs, flushes, full chunks, tails, chunk links and assembly at the previous default alignment. No concurrent workers, prefetching, dirty writebacks, output stores, CRC table, instruction cache or overlap between phases.

**Every row at four lanes matches** the common fields of the prior plain [stream control](../2026-12-08-routing-and-spelling/open_walk_skip/fold_stream.csv) and the edge-only [h0s1 control](../2026-12-08-routing-and-spelling/open_walk_skip/anchor_order.csv). There are **1,660,579 compulsory edge fills at every width**. Add that number to either refill column for its edge total. All-stream counts include the edges.

| K | Edge-only refills | Shared edge refills | All compulsory | All refills | All fills |
|---:|---:|---:|---:|---:|---:|
| 1 | 5,792,114 | 8,841,266 | 5,129,958 | 13,064,118 | 18,194,076 |
| 2 | 6,009,821 | 9,251,397 | 5,144,870 | 13,665,511 | 18,810,381 |
| 4 | 6,274,663 | 9,825,818 | 5,174,694 | 14,720,799 | 19,895,493 |
| 8 | 6,602,763 | 10,584,625 | 5,234,342 | 16,079,151 | 21,313,493 |
| 16 | 6,798,637 | 11,134,188 | 5,345,184 | 16,780,523 | 22,125,707 |

At K = 4, 79.1% of edge misses are refills in isolation. Sharing raises the fraction to **85.5%**. The 12:46 visit-only count omitted the later tag and control accounting. The shared model has 11,486,397 edge misses, including 14,026 outside successful visits.

### Dependent misses

Count maximal nonempty runs of consecutive visits by one lane for which the successful edge issue misses. A hit breaks a run. End it at a segment boundary even when the slab is immediately reused. Other lanes do not break it. Non-emitting loads update both caches and cost fills but do not themselves extend a run. This means a stopped batch can warm a later visit. The lane ID follows its active slab through swap-remove. The histogram file gives counts for lengths 1, 2, … per lane over all blocks. Percentiles below pool all runs. This measures consecutive misses. Hits still carry dependencies too.

| K | Shared runs | Mean | Median | p95 | p99 | Max | Edge-only mean / p95 / max | Mean active lanes | Visits in full batches |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 4,402,154 | 2.384 | 2 | 7 | 12 | 177 | 1.939 / 5 / 177 | 1.000 | 99.99% |
| 2 | 4,490,314 | 2.428 | 2 | 7 | 12 | 205 | 1.955 / 5 / 205 | 1.887 | 94.00% |
| 4 | 4,610,194 | 2.489 | 2 | 7 | 12 | 162 | 1.975 / 5 / 162 | 3.152 | 81.07% |
| 8 | 4,742,106 | 2.578 | 2 | 7 | 13 | 149 | 1.997 / 5 / 149 | 4.383 | 56.57% |
| 16 | 4,805,573 | 2.657 | 2 | 8 | 13 | 119 | 2.008 / 5 / 111 | 4.867 | 6.56% |

Mean active lanes = visits divided by successful batches, counting each initial word as a singleton batch. Full batches exclude those starts. Rank samples make unequal segment lengths. At K = 16 there is no refill segment waiting when the first segment ends. Doubling K from 8 to 16 adds only 0.484 active lanes on average. The worst streak shrinks while the typical run lengthens.

### Where the crossover is

A cache trace alone cannot identify it in cycles. Use the measured batch histogram H[h] for h shared edge misses. Give each successful batch ceil(h/P) serial rounds of miss service if P misses overlap, no overlap across batches, zero charge for hits, and one round per non-visit edge miss (including tag operations). Sum those charges. At P = 1 the result must equal shared edge misses. This idealized calculation ignores merging beyond the LRU trace, issue delays, hit dependencies and overlap with non-edge work. P is an assumed capacity, independent of associativity and K.

| K | P = 1 | P = 2 | P = 4 | P = 8 | P = 16 | Walk instructions/visit | Explicit unroll |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 10,501,845 | 10,501,845 | 10,501,845 | 10,501,845 | 10,501,845 | 33.977 | 33.977 |
| 2 | 10,911,976 | 8,722,370 | 8,722,370 | 8,722,370 | 8,722,370 | 33.039 | 33.039 |
| 4 | 11,486,397 | 7,745,480 | 6,430,931 | 6,430,931 | 6,430,931 | 32.423 | 32.423 |
| 8 | 12,245,204 | 7,548,763 | 5,345,318 | 4,639,758 | 4,639,758 | **32.058** | **32.058** |
| 16 | 12,794,767 | 7,682,433 | 5,290,690 | 4,287,896 | 4,090,513 | 35.033 | 32.200 |

The fewest rounds are at K = 1 for P = 1, K = 8 for P = 2, and K = 16 for P ≥ 3. At P = 3 the last advantage is only 6,380 rounds out of 6.06M. At P = 4, **4 → 8 saves 16.88% in aggregate** and improves all 233 blocks. **8 → 16 saves 1.02%** with 135/233 improving. The largest tested overlap still leaves a long tail.

[Instruction driver](../2026-12-08-routing-and-spelling/open_walk_skip/instruction/scale.py) · [default](../2026-12-08-routing-and-spelling/open_walk_skip/instruction/scale.csv) · [unrolled](../2026-12-08-routing-and-spelling/open_walk_skip/instruction/scale_unroll.csv)

One matched C++ binary per build uses the previous plain kernel at each active width, including tail widths. GCC 14.2 emits one spill call site per lane through width 9, then a loop with one call site. Directing GCC to unroll just the emission loop removes **95.2% of the 16-versus-8 instruction penalty**, leaving all counts through K = 8 unchanged. Instruction-cache pressure is outside the model. This sensitivity matters more than any inference from the default 16-lane code.

For an explicit break-even test let I be walk plus scalar assembly instructions, W service rounds and F all fills. Score I + aW + bF, with a the exposed instruction-equivalent cost per round and b residual traffic cost per fill. Keep the two costs disjoint. Neither coefficient was fitted.

- **8 versus 4 at P = 4.** Eight wins if 1,418,000 b < 9,635,507 + 1,085,613 a. It saves both instructions and rounds while raising traffic by 7.13%.
- **16 versus 8 at P = 4, explicitly unrolled.** Sixteen wins if 54,628 a > 3,786,695 + 812,214 b. Even at b = 0 it needs 69.3 instruction equivalents per saved round. At P = 8 that falls to 10.76. At P = 2 it loses on all three terms.

**Next decision.** Check 4 versus 8 in the actual plain Rust M2 loop in the container, preserving the slice consumer and full-width/tail breakdown. Keep unrolled 16 as the sensitivity control if the code shape and overlap support it. A nominal width, a shorter maximum run or a lower instruction count alone cannot establish a hardware win. No claim of Rust Callgrind or i9 timing here.

## Reproduction and scope

Use the [12 pinned windows](https://github.com/lmmx/mibz2/tree/a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a/windows/wikidata-20261019), Python 3.12, Linux x86-64, GCC 14.2 and binutils 2.44. Run from the repo with assertions enabled. [Summary and consistency checks](../2026-12-08-routing-and-spelling/open_walk_skip/lane_scale.py) read the checked-in CSVs after comparison.

```sh
set -eu
d=docs/journal/2026-12-08-routing-and-spelling/open_walk_skip
inc="$d/../bwt_surface_and_output_cuts/grammar"
tmp=$(mktemp -d)
set -- windows/wikidata-20261019/w*.bin
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" "$d/lane_scale.cpp" -o "$tmp/lanes"
"$tmp/lanes" "$tmp/lane_chains.csv" "$@" > "$tmp/lane_scale.csv"
python3 "$d/instruction/scale.py" --gap "$@" > "$tmp/gap_catalogue.csv"
python3 "$d/instruction/scale.py" "$@" > "$tmp/scale.csv"
python3 "$d/instruction/scale.py" --unroll "$@" > "$tmp/scale_unroll.csv"
for f in lane_chains lane_scale gap_catalogue
do
    cmp "$tmp/$f.csv" "$d/$f.csv"
done
cmp "$tmp/scale.csv" "$d/instruction/scale.csv"
cmp "$tmp/scale_unroll.csv" "$d/instruction/scale_unroll.csv"
python3 "$d/lane_scale.py"
```

The [13:39 counter](../2026-12-08-routing-and-spelling/open_walk_skip/instruction/count.py) now accepts the contraction unit's single counter symbol when no named subgroup is present. The old inline w00 output remains byte-identical. In each new build the w00 block counts agree with per-instruction instrumentation. The replay, join check and default widened driver also passed address and undefined-behaviour sanitizer checks on w00 with leak detection disabled. The data cover trusted large primitive cycles, with byte and CRC audits. Graph construction and audits are outside counted code. As at 13:39, the instruction control uses fixed storage, a direct map, scalar slice RLE1 and external CRC verification. Its last tag check can read the whole batch. The cache replay retains the short-circuit control path and M2 chunk links. The two screens answer different questions. Neither charges arbitrary corrupt input or all production fallbacks.
