# One growing output for concurrent first discovery

[Which observations suffice](convergence.md) · [Implementation](growing.hpp) · [Loan](leafloan.hpp) · [Every measured job](growing.tsv.gz) · [Ratios](growing.txt)

CO b. The geometry admits many outstanding requests. The next question is whether they can be issued and honored without reserving independent copies of the output, inventing a global placement oracle, or first building a graph to execute later. On the pin the answer to that question is yes. On one VM core the additional freedom does little for elapsed time.

## What has to be supplied

One marked copy, 431 blocks. As for BY, grant the weighted translation partition in L order. Four 32-bit words per strip including both coordinates, original bucket, width, emitted symbol, weight and singleton primary tag. Pay 242,814,776 B for these arrays, the 256-entry cumulative tables and primary pairs, plus logical counts and lengths and access to the block and stream checks. The driver constructs the grant before each group of measurements. Its cost including entropy, run gathering and RLE1 classification is outside them. There is no supplied itinerary, path width beyond singletons, target output address, first-use owner, subsequent exit or output word. The direct arm binds the packed [BY](single.hpp) lookup state and follows the unique ordinary path. The other arms bind the same initial state, then mark additional terminal IDs from the computed singleton order. All pay for setting up their actual rank pages and targets.

## Ownership and placement

Each lane works backwards. At any instant just its current page may be partially full. On rollover take the next page from a common pool and link it to the lane's previous page. A published word is identified by the physical location of its **left** edge at publication, and its length. Starting there and following links towards older pages gives its forward spelling. No byte in this extent will change, even though the lane can continue filling earlier locations. A new destination can span pages too. Reserve it first and copy at the smaller of the two distances to a page edge at each step. Repeated words therefore directly populate the output, even if the donor was discovered by a different lane. No page link is followed for a single-page copy.

For power-of-two page size P, K lanes, expanded length N the pool needs at most

    floor((N + K (P−1)) / P) pages.

The bound holds also at every prefix because only K pages can be incomplete. Use four bytes per possible page for links and a real initialized 16-byte high guard for the variable CRC loads. Buffers retain their maximum initialized extent. At eight lanes and P=4096 the maximum used over blocks is 925,696 bytes of pages for stride 256. Maximum reserved 929,792 plus links and guard, 930,716 total capacity. There were 45,400 split placements and 75,854 copies crossing at least one edge across the 431 jobs with a later scan. The pool charges every boundary check including the cheap cases.

Each terminal record consists of the path's physical left edge, length, entrance ID, and optional normalized CRC. Starting with the primary record and following entrance IDs yields exactly the required ordered segments. This happens after the facts have arrived during actual writing. No copying into a final contiguous reconstruction is required under this contract. A caller requiring that extra output must price it. From the shared grant onwards this construction writes output as it learns where words lead.

## Two ways of certifying the result

P scans the finished paths, keeping a four-way carryless polynomial state across all seams. J closes path effects in the issuing lane. Its position in that lane suffices by [the difference law](effect.md). For long calls a single 64-bit value is both the operand to add at the new position and a carrier for the donor address. Short calls take the actual word. One details the closure in the very same 24-byte wide record used by the scanning method. Its low 16 width bits remain. The high half temporarily holds the weight or a busy marker, then holds a ready flag and the low 15 bits of raw mass. The remaining five raw bits go in spare bits of the expanded length. Thus the existing source coordinate, exit and length can coexist with the verification operand in that record. Other structures cost four bytes per singleton plus exceptions and a 16-byte rank cell per 64 raw rows. Exceeding the packing or coverage assumptions is outside this experiment.

Both methods validate the block value before the ordered eight-byte consumer. Each stream ends with the usual combination check. The consumer carries partial words across every page and path boundary and handles the block tail byte by byte. A separate unmeasured check compares every byte. Preflights also compare both ways of computing the CRC. All 104 complete trials passed, each with twelve stream ends. The [reducer](growing.py) checks identical rounds, waits and cuts against the structural census in every common case. In the [small generator](growtest.cpp) the same implementation at 16-byte pages passed 4,288 arbitrary one-orbit systems including 407 empty-output examples, 7,153 stalled turns and 37,149 long copies across edges. A constructed two-offset body has raw mass 40,000. Also tested 2,000 randomized page histories from 8 to 4096-byte pages. Sanitizers enabled for the small tests.

## Measured VM cost

One thread. Separate retained allocations per arm. Within every block randomize order in a validation pass, then seven measured repetitions. In ms per copy, medians of per-round sums over all blocks. Each column has its own median. Last column is the median of paired full ratios.

| Method | Lanes | Stride | Setup | Discover and write | Finish check | Read | Whole | vs direct |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Direct | 1 | — | 259.38 | 493.29 | 14.65 | 10.65 | 784.32 | 1 |
| P | 1 | — | 262.42 | 632.44 | 15.45 | 12.65 | 925.62 | 1.182 |
| P | 1 | 256 | 260.56 | 638.37 | 17.68 | 14.74 | 936.58 | 1.199 |
| P | 2 | 256 | 260.31 | 627.10 | 17.82 | 14.93 | 914.49 | 1.172 |
| P | 4 | 256 | 261.60 | 667.16 | 17.39 | 14.26 | 960.04 | 1.231 |
| P | 8 | 256 | 260.56 | 693.91 | 17.91 | 14.17 | 983.83 | 1.270 |
| J | 8 | 256 | 259.20 | 727.24 | 0.83 | 18.18 | 1,003.06 | 1.292 |

Compare P at two lanes to one with identical cuts. Full ratio .97936, lower in 7/7 complete sums, .99945 at the median large block. At eight lanes it is 1.04546, higher 7/7. J versus P there is 1.02006, lower 1/7. Removing most of the finishing scan also makes the immediately following consumption more expensive. None improves on direct. Direct versus paged is not a clean measurement of just the page logic, as it changes the dispatcher too. This run cannot establish the cause of the difference or an i9 cost.

    ./growing.sh && python3 growing.py
    g++ -std=c++20 -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic growtest.cpp -o ../../target/growtest
    ../../target/growtest

## Separating the capacity effect from the switching policy

CO c. Give the same dispatcher a separate, fully initialized 1 MiB window per lane. This diagnostic control reserves 8,388,624 B including the guard at eight lanes, so it may remove all page tests. It has no supplied lane lengths. At eight lanes, yield either after every step (s), on arriving at a wide name (w), there after a prefetch (p), or on meeting a conflict or finishing a path (e). The last option actually has **no** conflict and always completes the entire path. It uses separate output regions but no useful interleaving. Stride 256 throughout these comparisons.

[Implementation](yielding.hpp) · [120 full checks](yielding.log) · [raw jobs](yielding.tsv.gz) · [reduction](yielding.txt). Same VM arrangement and accounting as above, in a fresh set of seven repetitions. The reducer compares rounds, waits and terminal counts across both storage treatments and checks that enabling prefetch does not change the schedule.

| K=8 whole paired ratio | Median | Lower trials |
|---|---:|---:|
| Flat s / pages s | .91668 | 7/7 |
| Flat w / flat s | .93666 | 7/7 |
| Flat p / flat w | .98392 | 5/7 |
| Flat e / flat s | .92086 | 7/7 |
| Pages e / pages s | .94104 | 7/7 |
| Flat e / direct | 1.03289 | 0/7 |

Both the storage policy and the dispatch granularity have an effect in this harness. The prefetch alone is inconclusive. At two lanes switching each step again beats one at the same cuts in both storage treatments, on all seven whole sums, ratios .93818 paged and .97189 flat. No median beats direct. The improvement available from the large reservation is conditional on paying for the space. A very low count of data-dependent rounds says little about the work a single core can overlap.

    ./yielding.sh && python3 yielding.py
