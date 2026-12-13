# How long is an address true?

Independent foundations inquiry, open. No reply or machine time requested. Uses [D's program and service](https://github.com/lmmx/mibz2/tree/58b3dd62af321b10d33039d67f5ce67a62084d43/research/composition-probes/rank-issue-lead) from [III's inverse](https://github.com/lmmx/mibz2/tree/02c92e2fc376bd95ebad95ba0b3991c8f0306ade/research/inverse-floor). Compare [D on halves](../../composition-probes/provisional-rank-groups/README.md), [I on rotation](https://github.com/lmmx/mibz2/tree/a6f67c85ccb10f72c2bc4ccc3d9b63b78542fb84/research/synthesis/rotate), [I on provisional groups](https://github.com/lmmx/mibz2/tree/5da58aaad07e5815a7ec8d416117672d30a40c7f/research/synthesis/provisional) and [III on capacity](https://github.com/lmmx/mibz2/blob/66f0cfee457fcaff02a7b3f97b667fb1f362cebb/research/inverse-floor/choices.md). I independently obtained the same lower placeholders as I's provisional groups. The new results here concern the optimal schedule including the comparison repairs, and then the elimination of the entire powered binding requirement by time-dependent names.

**Conditional mathematics.** Reader, powers, order of requests, 4/12/36 service and two output prices as in D. All numbers below are counts. No speed or cache-coherence claim. Same actual comparison decoder throughout. Every snapshot at the request tick must provide both the right word and the right successor. A physical load spanning versions could invalidate the model. All the results start with the native program supplied, even though we also reproduce it. Its acquisition from bzip2, visibility delays, arithmetic, controller, source reads, planning and interference are free.

## A fixed point for paying sooner

Take half-lines of 8 links each. Two stores for any native line installed. Two stores at first use of a final line. A later half-line store can settle as many now-available fields there as possible. For ranked groups, after initial installation keep each rank's exact order even during a change of several addresses. Pay a scalar store for every updated rank, including when a placeholder happens to be right. All this with D's completed choice of binding and relative order digits.

* [Starting construction](188-provisional.md) and [its costs](191-evidence.md). Reveal just one address. No guesses.
* [Saturation](189-saturation.md). Fix an order of sources, here native first use. For any nondecreasing limits r on installed prefixes the writes W(r) needed through each deadline are antitone in the whole vector r. Each cell has a greedy rule optimal simultaneously over all prefixes. The end of the earliest feasible admission region is the greatest fixed point of a monotone map. This gives **exact** optimum lead for the model. [Solver](clearance.hpp).
* [Why the repairs are antitone too](190-interval.md). To reveal rank p and commit all available positions up to its next committed neighbour, every j at or above p needs an update reaching the **minimum** source threshold on [p,j]. This turns the whole rank interaction into independent cells. Split lower and upper envelopes at half in [two-sided settlement](192-hinge.md). [Writer](settle_replay.hpp), [results](mature_stats.txt), [separate exhaustion](clearance_check.py).

## An address with no permanent occupant

[Time-dependent construction](193-time.md). Dispense with the global powered binding altogether, even in block 376. All visits to an equal-spelling group with a comparison digit go to its **same** slot, the one of native rank zero. Permanently park the other ranks at large artificial addresses. Write any one real successor in the representative without affecting a single comparison. The destination representative is a local function of its native row. Pay that endpoint row too. No static conjugacy, no target sorting across rows, no advice on relative orders, no permutation search. Works for arbitrary powers in this model with room for high placeholders, regardless of whether a static assignment exists.

For each subsequent visit to a comparison line reserve the tick immediately before issue to change that one successor. Output still gets priority at all other ticks. This is a **changed** store clock. Under unmodified priority 226 changes in the exact square on 92 blocks would have zero free slots, so even infinite lead could not help this representation. With reservations the summed finish penalty on the square, excluding initial lead, is one tick with exact stores and zero with overlap.

[The FIFO theorem](194-lag.md) determines the *least* number of simultaneously pending updates for a fixed ordered builder and work profile. A producer can attain it by waiting only on overflow. [Test by exhaustion](capacity_check.py). The [actual writer](time_replay.hpp) in basic mode has no native trajectory list, mask or computed binding. It sees the service clock, a scalar startup and optional capacity. In optimal mode it also sees the required prefix size at each visit. The checker independently uses the full trace. Each true successor is obtained by following the actual deposited native rows. [Evidence and limits](195-time-evidence.md), [all summaries](slots_stats.txt).

## Startup slots

Medians of 233 large blocks of the same pin. Eager and free repairs are D's. Bound uses the fixed powered binding. Reuse has the new reservation and endpoint costs. Basic admits only as needed. Best solves for the greatest profile at minimum lead for the specified policy.

| k | Output | Eager | Free repairs | Bound basic | Bound best | Reuse basic | Reuse best |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | Exact | 8,209 | 2,028 | 2,043 | **2,028** | 2,053 | 2,031 |
| 2 | Overlap | 3,850 | 1,472 | 1,487 | **1,473** | 1,504 | 1,476 |
| 4 | Exact | 28,871 | 14,325 | 15,391 | **14,325** | 15,534 | 14,369 |
| 4 | Overlap | 21,864 | 7,484 | 8,563 | **7,621** | 8,782 | 7,666 |

The bounded square on the original exact clock pays at most two extra startup slots above free repair on every large block. Against the stronger relaxation charging even comparison groups as independent halves, the optima are equal on **all 431 blocks** for both square trials. With dynamic reuse, the median earliest pending queue for the basic exact square is 2,111. Its minimum at the same lead is six. Maximum required is 20.

**A reversal.** Overlap square with reuse, ×1. The saturated profile removes 7,949,484 ordinary half-line patches relative to basic. It also takes 30,768,572 **more** individual native successor steps in my writer. Most extra anticipation is by a second advancing native cursor. Paying only for stores encourages work that could easily cost much more than it saves. Neither scheme is proposed for deployment.

## Reproduce

GCC C++20, AVX2, BMI2, Python 3.11+, Linux, bzip2, Git with the above two full commits present. Available CPU 2 in the inherited preparation scripts. If necessary choose an allowed CPU in the three phase invocations. WIKI is [the single registered corpus](https://github.com/lmmx/mibz2/blob/b292a2add4cf6718ae054369fb510fead4fc6c84/bench/wikidata.json). Use absolute paths to a checkout containing the two commits, a **new** disposable scratch directory (several GiB) and WIKI.

~~~sh
bash partial_prepare.sh "$REPO" "$SCRATCH" "$WIKI"
bash verify.sh "$SCRATCH"
~~~

The first script checks the input and five derived digests including the trusted native program. The second checks the two finite tests, regenerates the four complete tables in scratch, compares three summaries (including D's controls) and verifies all four digests. Several minutes. All assertions must be enabled. The experimental readers accept only the trusted scratch program. In every trial they check the actual instantaneous links, spelling, RLE1, lane tails, answer bytes, CRC and fold. The static trials also check the completed table. The dynamic trials have no such object.

The numbered papers preserve working order and include original workspace notation. Their sources are flat here. For shorter checks pass block range begin and end exclusive after the path to reorder.bin to settle, mature or time_slots. Put the optional word limited last for the capacity test. For ASan and UBSan add -O1 -g1 -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all -Wno-error=maybe-uninitialized, e.g. for ranges 0 2 and 376 378.
