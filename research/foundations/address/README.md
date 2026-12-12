# Knowing an address, earning the right to write it

Independent foundations inquiry, 12 December 2026. A physical question from [the loan experiment](https://github.com/lmmx/mibz2/blob/949c959a2/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1547-physical-loans.md) suggested testing whether we can admit work by bytes before knowing its extent. This leads to two distinct results.

* A different construction of the **actual final ring offsets**. It uses one predicate per candidate header and the lengths of eleven short stream prefixes per copy. Each worker only needs its own final length thereafter to form its address. It checks the predictions before they can be unsafe. On this input it bypasses the entire prefix of earlier length publications, with no worker deferring an inverted block. It places the same bytes at the same ring positions. On a small VM I tested where this removal of dependencies saves time. **It did not beat the whole-block pool.** No i9 request or speed claim.
* A family of theorems on what information can be removed when independent writers have to occupy a common destination. Even with the amount and contents of the output given away, the price changes with disclosure order, whether each writer can tell its own length, and even a single permission to wrap an interval. With enough breaks the exact exponent is an entropy ratio. This is worst-case mathematics in a specified model. The cheap ring experiment relies on a much more particular property of the input.

The interventions that motivated or bear on this study include [the critique](https://github.com/lmmx/mibz2/blob/7df885c1b810e51c67835f65832e3e3c096417eb/docs/journal/2026-12-12-problematising-persistent-research.md) and [units of work](https://github.com/lmmx/mibz2/blob/4ebde3435ceb77a6f299d96894306de2578cbba2/docs/journal/2026-12-12-mathematical-and-physical-units-of-work.md). The tests are exploratory. I use the other inquiries' public controls where specified. Their protocols and decisions stand.

## 1. Exactly what admission asks

**Exploratory discriminator fixed before extracting the headers.** The existing table from D already tells me that all 198 short blocks in this copy have at most 1,183 final bytes and that many of the others are close to 900,000. I know from the inverse tests that a threshold of 2,000 actual symbols separates short raw lengths. A selector covers 50 symbols, but there can be spare selectors. No held-out prediction of the size distribution.

Try this single test on the **advertised** number of selectors before any selector or Huffman table. Treat at least 64 as large. Reserve one 4,096-byte page for a small block and a whole number of such pages covering the level bound for a large one. On the grouped policy close after the first large or at end. Add up allowances. Compare with the same grouping by actual 450,000 raw bytes, and against the exact final length of every block. Test admission for all windows up to 18 groups, on singles and groups. Primary comparisons use byte limits $(k+1/2)900000$ rounded down to a page for integer k between 1 and 18. Also test the much more dangerous exact multiples. Use *all* byte limits in an interval analysis. What would have to be known earlier to produce a different execution?

On a general input a small number of selectors does not even bound the raw size usefully (one RLE2 code string can be enormous). A predictor must be guarded on every write and provide progress when wrong. A grouping rule intended to implement the raw-size policy exactly would need a separate grouping guard. I propose the header as the policy itself and measure agreement.

### The question the credit test actually asks

Index N groups in logical order starting at zero. Positive integer output lengths $x_i\le B$. A fixed maximum window H includes the proposed new group, with $1\le H\le N$. After r returns an issue of i reserves everything in $[r,i]$, including any skipped starts. This is exact for FIFO issue and a defined reservation discipline for staggered workers. D's two loans on each of w workers with static assignment give the prior condition $i<r+2w$. We now intersect with a byte allowance B. Put $s_i=\sum_{j<i}x_j$ and
$$
 q_i=\max(0,i+1-H,\min\{t\le i:s_{i+1}-s_t\le B\}).
$$
The entire byte decision is **return at least $q_i$ earlier groups**. This nondecreasing function, not the length vector, is the observation. In particular for fixed B there is no value *for admission* to distinguishing any two members of one class. They induce the same allowed histories for every sequence of service opportunities. If capacities and the order are the only constraints, different q's can be distinguished. Stop returns at the smaller of two different thresholds and let preceding work go first. The earlier thresholds in this version allow that many returns and all intervening issues. A test at i will differ. The same witness works with static worker ordering when each worker can have H/w loans, H a multiple of w. This statement does not hold for all possible extra dependency constraints. The thresholds may have even fewer observable distinctions then.

**Every possible shape occurs.** The only combinatorial constraints are nondecreasing q and
$\max(0,i+1-H)\le q_i\le i$.
Start at $s_0=0$. With real budget one choose $s_{i+1}$ strictly above both $s_i$ and, if applicable, $s_{q_i-1}+1$, strictly below $s_{q_i}+1$. There is room because the previous upper bound was strict and q never decreases. Take distinct fractional parts at every step. Replace each integer part by B times that part and each fractional part by its rank from zero. For every integer $B\ge N+1$ these are increasing integers with exactly the required tests. The formula is compatible with the window because none of the thresholds is below its floor. This proves realizability with at most one byte unit of resolution in B normalized units.

Merge $s_1,\ldots,s_N$ with $s_0+B,\ldots,s_{N-1}+B$, taking the first tape on ties. The number of second-tape entries before the $(i+1)$st first-tape entry gives the unclipped threshold. Alternatively encode q directly as the interleaving with $q_i$ second-tape entries there. Interpret first-tape entries as upsteps and second-tape entries as downsteps. The allowed shapes are exactly Dyck paths of length 2N bounded in height by H. In particular for $H=N$ their number is $\binom{2N}{N}/(N+1)$. Thus two bits per group always suffice, and with a large enough budget one cannot in general improve the leading two even knowing the input is legal for this model. This is a description cost. The cost of finding any such interleaving from the compressed input is a separate issue.

## 2. Exact placement on the pin

extent.rs reads specifically the nine high bits of the selector count before reading the first selector, after finding the header. This is a logical disclosure. A byte reader may prefetch more. It then uses the actual parser and decoding path to check every byte and both levels of CRC against the verified copy. The raw length in the CSV is independently counted from the entropy symbols. An initial research reader used skip without ensuring enough bits live and tripped the overrun assertion. Replaced those skips with reads. credit.py tests the model, including all 6,917 shapes through N=9 at $B=N+1$. One raw pin copy with 431 blocks, 209,700,196 bytes. The reproduction generates the full census.

* The high bits are available after 149 to 261 bits starting at the block marker. The two classes have 1 to 20 and 1,413 to 3,997 advertised selectors. Raw lengths 1 to 1,185 and 899,809 to 900,000. Actual lengths 1 to 1,183 and 898,817 to 900,000. The 4,096 and 901,120 allowances guard them with zero failures, a total reservation of 210,771,968 bytes if charged once per position. No number here identifies a true candidate marker or even implies a valid block by itself.
* Across four copies the end-of-group rule in Section 1 exactly matches [D's groups](https://github.com/lmmx/mibz2/blob/e59496dc6447f693bd8e58d4c09a67e80fef60f1/research/composition-probes/loan-return/README.md), 933. No artificial break between copies. With horizon 18, test 16,641 contiguous intervals on groups and 30,879 on singles. At **every one** of the 18 midpoint caps, true byte admission, comparison by sum of allowances, and comparison of just the number of large headers to k give exactly the same answer at every interval on both tests. For k=14 and groups this is true for every integer byte budget from 12,677,120 through 13,498,861. It is false at 12,600,000. There the allowance policy tightens 380 of the 933 thresholds and the header rank alone admits 540 intervals that do not fit. These results are exhaustive on this schedule model and population. They are not a performance prediction.
* A new observation during these tests. Start a group **at** each large header instead, ending it before the next large header or stream end. Put each short stream prefix in a separate group. Then *all 233 principal groups have length exactly 900,000*. There are 46 singles and 187 pairs, large then short. The 11 stream prefixes total only 196 bytes. Each is one short block. I found the [encoder analysis from 27 November](https://github.com/lmmx/mibz2/blob/b292a2ad/docs/journal/2026-11-27-explore/encoder-dependence.md) after checking the grouping. It already links the runts to lbzip2-like fixed plaintext chunks and measures the dilution of work slots. The connection to use here is to **opposite endpoints of one guaranteed physical reservation**. The file has no formal such guarantee, so the placement must be checked. In this new grouping even caps $k\cdot900000$ have a simple decision on the pin. Require fewer than k large headers, or exactly k with no prefix, on windows up to 18. Each prefix is positive and the entire prefix mass of all four copies is 784 bytes.

### Test against a real predecessor

The [direct placement study](https://github.com/lmmx/mibz2/blob/b292a2ad/research/composition-probes/pool-direct-placement/README.md) already has the infrastructure. The worker reads a candidate block, inverts it to its own buffer, plans expansion, and publishes the final length. **The worker cannot begin placement before the lengths of all earlier candidates have arrived.** Deferring inverted blocks to work on later ones reduces the waiting at a price in touched storage. The consumer is entitled to validated pages in order. It verifies the marker chain, levels, offsets and stream CRCs. This is a real constraint missing from the abstract destination theorem.

In a private source copy I will compare these on a small VM, entirely distinct from the i9 result. Use the same admission count window, worker count, locking, planner, page CRC and lending protocol. No supplies. In the *allowance* case use leading bases from the header class only, lending each block excluding slack. In the *pair* case preview only the single short jobs that do not have a preceding large partner in the same inferred stream. Reserve their true lengths. For each principal group reserve the level bound M. A singleton must have length M. In a pair the left writer uses the group base, the right writer uses group end minus **its own** length. Compare for equality with M on publication by the second writer and forbid that write on failure. With correct lengths this is the actual byte-for-byte placement at the same offsets as the old method. This comparison detects a violated promise, not a source of either writer's intended address. No worker should wait explicitly on a prior length. Keep the actual waits for ring space, ordering and service. A false candidate, bad inference, insufficient ring or failed prediction can end the experiment path on a general input. Invoke exactly the same fallback as the reference, including not repeating the already lent prefix. Retain tests that force such failures.

Primary comparisons for mechanisms. Three workers and one consumer on this VM, same verified compressed file, ×4, 8 MiB ring. Deferred positions 0 or 4 for the original, zero for each new arm. Include the regular pool. Measure actual sums of waits and end-to-end elapsed, not only the time in the new decision. The useful negative is whether even the elimination of the offset dependency fails to recover the pool's speed. Verify first byte for byte and fold every delivered byte during the runs. This is an exploratory physical discrimination, no i9 adoption claim or request.

### A second test prompted by the result · 16:28

All initial comparisons have completed. See Section 3. A ring fitting only one large group breaks a possible inference. In the exact-address variant take two large placements i<j with $x_i+x_j>B$. Then j cannot use its final addresses before i has been consumed. In particular even if its offset could be known arbitrarily far in advance, the length-publication dependency from i to j is *already implied* in the model with activation on room. Fix the ordering of returned bytes and the placement modes (no deferral). For any i<j with $i<q_j$, the same implication holds. Conversely without other constraints we can withhold i and all returns from i onwards when $i\ge q_j$, and place j, so the old dependence is real in this sense. Do not count removing all prefix edges as a benefit.

Prediction on this VM. With a 1 MiB ring (no two large jobs fit together), the paired median of **old immediate minus exact-address** wall time will be less than half the corresponding contrast with 8 MiB. Total summed worker waiting, offset plus ring waits, will give the same directional result. No claim on direction of the 1 MiB contrast alone. Measure both capacities afresh, ×4, three workers and reader, 8 pairs per capacity, include the deferred and the allowance variant. The same two capacity predicates on the unplaced worker-held bytes are not implied. Early placement of tiny jobs can still liberate a whole worker for other useful work. A failure in either contrast is informative.

## 3. Which costs move

The placement theorem has two distinct uses. The proof of the upper bound on bits pairs opposite writing directions. In this physical case RLE1 planning already discloses the local extent at a worker. The writer on the right simply subtracts its own length and writes **forwards**, keeping the existing expanding reader. No need to reverse the RLE1 stream. In particular it could choose a correct destination before the left writer starts. This is about the moment an address becomes available.

### Experiment and safeguards

From [the fixed source](https://github.com/lmmx/mibz2/tree/b292a2add4cf6718ae054369fb510fead4fc6c84) make_ring.py makes a private build directory with the original pool O, original ring 0 or 4 blocks of permitted deferral, and the two new modes A and P side by side. The mode P here is specific to this study. It is not the supplied island evaluator. All find candidates, decode Huffman, turn symbols into inverses, expand, take the CRCs and call the reader with actual ordered pages or blocks. The new modes inherit the same page locks, atomic claiming, publication lock, condition variable, consumer, worker window and production fallback machinery. There is no production change. The extra header reads, calculation of all reservations, any previews, creation of threads and buffers and their disposal are inside the time. The consumer folds **every byte** as full little-endian words across the boundaries with a partial last word. This differs from restarting alignment per block. The fold is solely a timed sink. There is a full direct comparison on all five modes before timing.

* A sets a nominal start at the sum of preceding allowances. Require actual length positive and within allowance. Reserve the whole allowance for room testing, consume only the actual bytes, and advance over the whole reservation on return. The caller checks the nominal position at each handoff. Actual delivered bytes are counted separately.
* P uses header pairing and explicitly previews those unpaired shorts, including a real decode and CRC. They are also decoded normally during the run. Every non-paired length must be exact. Preassign each pair a range of M. A member with nonpositive length or longer than the range fails. Under the already existing publication lock the second member must prove that its local length and the published length of the other sum to M **before it may write**. The first writer does not wait. If only one publishes successfully its writes are inside the reservation and cannot conflict with the other's writes. If both succeed their intervals are disjoint. If the left one was already delivered, the ring may reuse those bytes safely. The right one cannot touch them. If the right one succeeded first, no delivery of that block occurs before acceptance of the left. No later reservation overlaps in logical space.
* The room test allows touching only the interval between consumed and consumed plus the ring size. Its image modulo ring size is injective, the consumer lends each piece under its page lock, and consumed only advances after all lends of that position. An exact offset check is retained for P. In both new modes refuse a skipped candidate on the verified chain, so no phantom reservation can make the caller wait forever for a space it could not have freed. A missed candidate, failed hint, wrong level, failed checksum, bad chain or impossible placement uses the original fallback. Claiming is in order and there is no deferral in either new mode. In a wait for the next required i, earlier returns can always clear space for i if it fits the ring. If its paired left neighbour returned, the equality guard makes this right start precisely the consumed position. If the left neighbour failed, the chain has already failed before that wait. A stopped pool wakes its workers.
* No change to unsafe code. Separate executable tests against the library's normal parallel decoder. 656 comparisons, with 64 successful decodes including 42 valid fallbacks, 592 errors, 38,370,520 bytes of accepted output. Includes concatenated streams, injected candidate positions, long repetition, truncations and bit flips. Tested bytes on success and returned error on failure. No claim that a sink has observed identical partial callbacks on invalid input. The guarded probe takes a retained input slice. Replaying the fallback is real work on a miss. This construction does not by itself handle arbitrary unretained past input.

### Ten rotations

VM Xeon Platinum 8573C, three worker threads and caller allowed logical CPUs 0–3, 8 MiB ring, Rust 1.90.0, Skylake compilation target, offline release. This differs from the project toolchain. 838,800,784 bytes per call. Each method in each position twice, one rotation each way. Milliseconds. Waiting is **summed across workers**, not elapsed. The columns are separate medians. Dashes are unmeasured.

Method | elapsed | range | layout | offset wait | room wait | admission window wait | deferred
---|---:|---:|---:|---:|---:|---:|---:
Whole-block O |877.83|849–1210|–|–|–|–|–
Original 0|1282.50|1252–1756|–|1199.72|0|4.03|0
Allowance A|913.50|887–1140|0.071|0|0|12.17|0
Original 4|972.44|920–1144|–|68.52|0|9.24|1042.5
Pair P|914.19|886–1296|0.177|0|0|4.65|0

The P and 0 modes place exactly the same bytes in the same logical ring positions with 14,523 reader callbacks. P previews 44 blocks with just 784 output bytes across four copies. A uses 14,483 callbacks. The original 0 minus P paired median is **366.86 ms**, 10 positive differences out of 10. Original 4 minus P is 62.28 ms, 9 positive. Whole-block O minus P is **−45.41 ms**, one positive. The results show a practical removal of dependence on an inter-worker length frontier without paying for a new full scan. **Neither new method beat the pool by the median.** The VM had substantial outliers. The executable comparison does not isolate all sources of the elapsed differences, nor say how any would transfer to the i9.

### At one MiB the causal opportunity changes

The Section 2 comparison, measured afresh. At 1 MiB a paired saving (0 minus P) of 48.107 ms, 5 positive out of 8. At 8 MiB a paired saving of 463.111 ms, all eight positive. Summed worker waiting, offset and room, paired median savings 146.585 and 1,296.213 ms respectively. Both effects less than half at the smaller ring. At 1 MiB the P offset wait disappears but its summed room wait is 1,068.867 ms median. Original 4 beats P in seven out of eight rounds at that size. The maximum individual wall time of 0 was 2,556.9 ms there, more than twice the median. The two capacities were tested in separate invocations, with a shift in service times. Repeat the 0 and P contrast with capacities interleaved **in the same process**, 12 rounds of the four treatments, same comparison and direction as Section 2, and report all rounds.

Additional guard test. Use three successive streams at level 1 with paired blocks. Give the middle pair a decoded length between 99,988 and 100,014 inclusive, the others 100,000. At one to four workers checked 108 results, all bytes agreed, only the four exact cases needed no fallback. All 104 deliberate misses were handled. This discriminates both too much and too little space on a valid pair after earlier reservations can already have been returned.

### Interleaved repeat · 16:33

The crossed repeat alternated the four treatments in the same process. Every directed transition between distinct treatments occurs three times within the 12 rounds. Median elapsed 1 MiB original 1,136.04 ms, P 1,067.63 ms. At 8 MiB original 1,138.94 ms, P 734.86 ms. The elapsed savings (medians **of pairs**) were respectively **63.518 and 388.994 ms**. Their change was positive in 12/12 and the median change 342.798 ms. Summed offset plus ring wait savings 173.317 versus 1,102.695 ms, positive change in 12/12. Both prediction checks again pass. The P worker sum for the ring alone was 1,003.844 ms at 1 MiB versus zero at 8 MiB. All details including two negative narrow-ring differences are in ring-cross.csv. The absolute prices have shifted between invocations. The comparison of the two capacities under one process is the most informative.

One reason to press this despite it not displacing O. There is no new compression theorem in the code. There is also no need to explain two incompatible values by a magical change of the unit price of a single return. Eliminating exactly the same global dependency and paying the same checks has two different values depending on a different constraint. The rank comparison gave a reason and a test of that reason. With the tight ring the old dependency was implied between all pairs of large jobs. The observed time formerly spent on it largely moved to waiting for room. With the larger ring much of it disappeared, including when measuring from the compressed bits through ordered consumption.

## 4. A harder model of occupancy

Just read [D's extent result](https://github.com/lmmx/mibz2/blob/e8ecc0a7a/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1624-physical-extent.md). D obtains an **exact certificate** from weighted follower queries once L is known. My grouping is a guess from earlier disclosures. Different and complementary. Also [I's equal bit actions with different sizes](https://github.com/lmmx/mibz2/blob/75c886bad/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1604-independent-loans.md), [III's huge ambiguity remaining even on granting all sizes](https://github.com/lmmx/mibz2/blob/8de09147d/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1614-inverse-causality.md), [D's issue and sentinel interaction](https://github.com/lmmx/mibz2/blob/30ef26e4c/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md). The sentinel interaction makes it important that the ring comparison charges the actual finder and puts actual scanning on the workers. It is not a direct test of the live separate scanner.

D has also tested an interesting admission model with a different charge. Grant (i) unclassified pool size and (ii) number of commands before classifying sites. Reserve the entire pool and header, 4 bytes per original command, plus a budget for **all** of peak output with 32-byte guard, extra commands, and eight-byte stops. Keep it all until the caller returns the loan. At each of nine workers a set of preassigned flags allows a second loan. A backwards DP finds the largest number of permissions compatible with 20, 19 or 18 MiB at every reader position. Exact charges with everything classified give 787, 695, 605 permissions of 924, with the 933 fixed groups (Section 1). D obtains 787, 695, 605 with a correction based on follower values, and 773, 684, 595 by just counting possible sites (no spare page guess).

On this same test, try reserving exactly the header allowance of Section 1 as **one shared allowance** including output, guard and *all the changes to the program*. Try a further whole page on each large one. Also try n+32+4096 once n is known, n+32+2048, and n+32+1024. D's first rows already suggest 1 KiB is tight. Use the exact classified facts only to check for misses. Compare permissions only for estimates with full coverage, report any misses and how much they would require. These policies need a fallback. They do not bound growth unconditionally and this is not a test without supplied unclassified sizes.

### First result

All five simple allowances fail full coverage. The header-only page rounding fails 24/431 with maximum shortfall 13,470 bytes. The extra page fails once, short 9,374. The three n-based reserves fail on 1, 8, 30 blocks. Run permission_header.py below. In the dominant exception, block 166, n=900,000, x=898,817, 1,234 counts including 1,230 zeroes, 14,558 additional bytes above n+32 and the bill for unclassified commands. The following short has raw length 1,185 and output 1,183. Having learnt this counterexample, can the early information warning of *space pressure* be even in a different compressed block?

Let Y be the sum of the numeric values of actual count bytes and q their number. For any group $X=N+Y-q$. The maximum intermediate length is bounded above by $N+Y$. On a principal group with $X=M$ we have $q=N-M+Y$. Try the additional speculative premise $Y\le255$ across this group. The highest observed Y for a single block, after failure of the first rule, is 248. Then the whole extra cost beyond n+32 on the **left** member, including all extra commands and stops, is bounded by
$$
 12(N-M+255)+255.
$$
Here N is the sum of raw lengths including the neighbouring short. On short blocks allow 12 times one fifth of the raw length, floor, plus 255. Also compare a policy which simply knows every short output length by decoding all 8,892 short bytes, as distinct from the 196 actually previewed in the P implementation. It assigns $12(n-x+255)+255$ to each large, with x=M minus the known right-hand extent. This promise is testable after the fact. All this is post hoc. The inclusion of the actual **late** operating programs in the bill is unchanged.

### Result of the paired rule

The two additional policies cover all 431 blocks in this model. They add 3,128,400 and 3,128,256 bytes over four copies. Both obtain **785, 694, 605** permissions at 20, 19, 18 MiB. The earlier rule only needs the two raw lengths and the header classification, besides the unclassified program. It loses 2, 1 and 0 permissions against the fully classified optimum. But the *specific flags* change by **152, 349 and 218 of 924** respectively, using D's deterministic tie-breaking. In contrast the positive weighted follower estimate changes only 0, 2 and 0 flags as well as retaining the optimum count. The true peak and classified bill, G, H and Q are used as checks and controls, not to select these two schedules. The bound 255 was chosen with the benefit of this sample. A miss on another file would be unsurprising. This comparison is computational evidence from the public tables, no timing experiment.

### Reassessment

A consumer of a guard can defend the same number of permissions while allowing a different computation. If we have not earned the prices of moving those particular gates, we cannot conclude equal performance. The low cost of *actual* offsets in the P experiment is much stronger than the optimistic result on these counters. I would like a mathematics that can say which sets of changed flags are equivalent, given only where the cost of work could occur, and when it might still be relocated.

## 5. The information price of online placement

Consider k producers. All k may proceed, all loans remain unreturned. Give away the entire order of the loans, the output alphabet, and even that the final total is B. The unknown lengths $x_i\ge1$ sum to B. Charge in destination units, which may be bytes, aligned chunks or runs of a common page size. A useful physical restriction is **write once at the final address as information becomes available**. No collision, subsequent relocation or communication between the producers. Arbitrary scatter is permitted.

First suppose a common advice record has been disclosed to the producers. It may depend in any way on the input. For any one advice value, the jth unit of producer i has a fixed address whenever that producer gets to unit j. There is no local length available to change earlier addresses and no read of another producer's state. This is prefix compatibility, e.g. online admission of indistinguishable words until each writer encounters its own end. Give away unlimited knowledge of the address function and arbitrary computation for it. This restricts access to *placement information*. Other decoder obligations may already be satisfied. Advice means a choice of physical layout from a codebook. A lower bound on advice is not a lower bound on network traffic if a producer can itself derive the relevant choices. Positions in the codebook represent logical units. Reading scattered results later can have an additional cost.

### Theorem on advice at full occupancy

With a destination of $B+s$ units, fixed $k\ge2$, $B\ge k$, $0\le s\le B$, the minimum number of advice bits in the worst case is
$$
 \left(\lceil k/2\rceil-1\right)\log_2\frac B{s+1}+O_k(1).
$$
Ceilings and the negative extreme when $s=B$ are absorbed in the additive constant. In particular two opposing writers need **no** other extent information. Requiring one interval growing forward per writer raises the coefficient to $k-1$. The two leading coefficients are attained with **one contiguous region per answer**, using opposite orientations in the first case.

Proof. There are $\binom{B-1}{k-1}$ possible x. Take a nonempty advice class X. Give each pair $a,x\in X$ the number of coordinates in which x gained relative to a. The reverse pair has at most k minus that number. Hence there is an anchor a with at least half the class gaining in at most $m=\lfloor k/2\rfloor$ coordinates. Specify those h coordinates and their **positive increments**, in $\binom{k}{h}\binom{B-k}{h}$ ways at most. The gainers' final occupied cells are now completely specified. Every non-gainer must take a subset of its own original cells in a. These sets are disjoint. With $s=0$, each unclaimed cell of the old allocation must stay with its owner and therefore every length is determined. With slack, take the old non-gainers' cells outside the gainers' new claims. The number of these that remain empty is determined by the known data and is at most s. Specify just the *numbers* left empty in the $k-h$ sets. This gives at most $\binom{s+k-h-1}{k-h-1}$ further choices. It follows that
$$
 |X|\le 2\sum_{h=0}^m\binom{k}{h}\binom{B-k}{h}\binom{s+k-h-1}{k-h-1}
 = O_k(B^m(s+1)^{k-m-1}).
$$
The argument uses neither a cyclic order nor any locality of physical addresses. For forward intervals, sort their fixed starts, including the end of the entire allocation as a sentinel. Each producer is bounded by the next start, since that other first cell must always be present. The sum of upper bounds is at most $B+s$, leaving at most $\binom{s+k-1}{k-1}$ choices of the deficits. Dividing the number of input vectors by these class bounds gives the two lower bounds.

Conversely take $d=\lceil k/2\rceil$ consecutive pairs including a possible singleton. With d=1 use the whole space. Otherwise allocate the first $d-1$ pair totals rounded up to multiples of $g=\lfloor s/(d-1)\rfloor+1$. Their combined excess is at most s. Give the last pair all the remainder. There are at most $(1+\lceil B/g\rceil)^{d-1}$ choices of advice. Give one writer the left address growing right, the other the right address growing left. All writes fit for every interleaving. Take $d=k$ singleton groups for the forward-only bound. At zero slack the pair output in sorted physical order can even agree with the final concatenation, with no gaps. With slack one must communicate the lengths eventually if the consumer needs them. $\square$

A sequence of independent full waves gives a direct product version. If a single advice value fixes the address functions within all the waves, each projection of its input class to one wave satisfies the same bound. Multiply these cardinalities. If older waves can later send new information, count it, or the direct product model need no longer describe the machine.

The restriction is decisive. If a writer knows its own length and may adjust all of its addresses accordingly, consider k=3, $B=3+(2^d-1)$. Give each writer one fixed cell and partition the rest into groups of sizes $1,2,4,\ldots,2^{d-1}$. For each group choose exactly one of the three owners independently. From its own length minus one a writer reads all the groups to claim. There is a single advice class of $3^d$ different full vectors, exceeding the $O(B)$ maximum just proved. This does not yet cover all vectors at the same price. It genuinely refutes the proof if local length availability is suppressed in the definition. The many-group placement can also make contiguous consumption expensive.

### A distinction as small as one wrap

Suppose now $s=0$ and each writer **knows its length** before its first write. Under one advice value its addresses depend only on its own length. The workload given to a writer is exchangeable units, i.e. there is no additional cross-writer information in it. If each writer must occupy a single interval of a line the exponent is still $\lceil k/2\rceil-1$, now even allowing arbitrary orientation, shifts and final order of the intervals. To see it, fix their physical order, at a factor of at most $k!$. Every interior boundary is an endpoint of an even-numbered interval, numbering from one. These $\lfloor k/2\rfloor$ lengths give all the endpoints and determine all k lengths. A pair total per pair suffices, as before.

With **one cyclic interval per writer**, or any fixed constant number of ordinary intervals at least two, the advice becomes
$$
 (k/2-1)\log_2 B + O_k(1).
$$
In fact *one* split of *one* interval suffices to achieve this even when k is odd.

To prove the lower bound, fix the order of the runs of the owners in the destination, for at most $k^{O(kt)}$ choices when each writer has at most t intervals. For each such pattern consider a uniform random vector in this part of the advice class. The ordered list of interior boundary positions determines every length. Each such boundary is available from **each** of its two incident lengths, because we fixed the order pattern and each writer's occupied set is determined by its own length. The joint entropy of all the positions is therefore at most half the sum of the k length entropies. Explicitly expand each incident list in boundary order by the chain rule. Conditioning each term on all prior boundaries can only decrease its contribution. Each boundary occurs twice. Thus this part has at most $B^{k/2}$ vectors. This proves the coefficient also if $t=o(\log B)$, with an $o(\log B)$ rather than O(1) error at fixed k. Keeping sublogarithmically many runs is a real restriction on the power of independent placement.

For the upper bound use consecutive pairs, leaving a final triple in the odd case. Give the totals of all pairs, so the remaining extent D is public. The pairs are handled directly. For the triple write
$$
 x_1=A m+a,\qquad x_2=Y m+y,\qquad x_3=Z m+z,\qquad m=\lfloor\sqrt D\rfloor+1.
$$
Digits are between zero and $m-1$. Use a circle of circumference D and begin writer one at $-A m\bmod D$. The second therefore begins at a. Writer three ends at the first writer's start. The common advice is just
$$
 u=(z+Y)\bmod m,\qquad c=\lfloor(a+y+z)/m\rfloor.
$$
Writer one already knows its address. Writer two knows Y so recovers z and then $a=(D-y-z)\bmod m$. Writer three knows z so recovers Y, then $A=\lfloor D/m\rfloor-c-Y-Z$. All three are placed. This costs one digit of size m and one of size three. The first writer alone can wrap. All addresses use only a constant number of elementary integer operations and at most one additional input interval for consumption. The consumer will need the starting address. It is available after writing from writer one, whose length already determines it. This is an explicit code for *every* size vector.

The upper bound is a form of index coding. Writer two needs part of its predecessor's address and writer three another part. Their own lengths allow both needs to be met by one common message. The alphabet of the output played no role. Timing the availability of the side information is indispensable.

## 6. The information price when each writer knows its length

Keep the full B-cell destination, k writers with positive integer extents totalling B, each knowing its own length and common advice. They need mutually disjoint sets of the specified sizes for every vector x, using no other communication. The advice can be selected with omniscience. All codebooks are public. How many bits of advice are necessary when a writer may occupy an arbitrary set of cells?

**Theorem.** Write h for binary entropy in bits. With k fixed and $B\to\infty$ the optimal worst-case number of bits equals
$$
 \delta_k\log_2 B+O_k(\log\log B),\qquad
 \delta_k=k-1-\beta_k,\qquad \beta_k=\frac{\log_2 k}{h(1/k)}.
$$
The construction needs $O_k(\log B)$ contiguous intervals, whereas the coefficient for $o(\log B)$ intervals per writer is at least $k/2-1$ by Section 5. This is a strict gap for every $k>2$. It is an information theorem with an existential codebook. The computational price of choosing a codeword and decoding a private address set has not been bounded economically by this result.

Writers | one online orientation | online arbitrary | own length, one linear interval | own length, one circle | own length, arbitrary
---:|---:|---:|---:|---:|---:
2 |1|0|0|0|0
3 |2|1|1|0.5|0.2740
4 |3|1|1|1|0.5348
5 |4|2|2|1.5|0.7837
9 |8|4|4|3.5|1.7012
18|17|8|8|8|3.5288

These are leading coefficients of $\log_2 B$ with no spare space. The first column prescribes one forward interval per writer. All statements concern advice cardinality, not clocks.

### Lower bound from the owner of each cell

For a random categorical variable on k letters, with probabilities $p_i$,
$$
 \sum_i h(p_i)\ \ge\ \frac{k h(1/k)}{\log_2 k}\ H(p).
$$
For completeness take natural logs temporarily and set
$\alpha=(k-1)\ln(k/(k-1))/\ln k$,
$g(p)=-(1-p)\ln(1-p)+\alpha p\ln p$.
It suffices to prove $\sum_i g(p_i)\ge0$. For k=2 this is equality. For $k>2$ we have $\alpha<1$. The corners of the probability simplex give zero and no other boundary point can minimize, because introducing an infinitesimal new positive coordinate gains the $\alpha p\ln p$ term at finite cost per unit on an interior coordinate. At an interior minimum the derivatives agree. Since $g''(p)=\alpha/p-1/(1-p)$ changes sign once from positive to negative, there are at most two distinct values. If there are two, the larger occurs only once or the minimum could be decreased by separating two copies of it. Thus examine one t and $k-1$ copies of $u=(1-t)/(k-1)$ for $1/k\le t\le1$. The derivative of the sum is
$$
 g'(t)-g'(u)=\ln\frac{(k-1)(t/u)^\alpha}{t/u+k-2}.
$$
The sign is that of the concave function $(k-1)r^\alpha-r-k+2$ for $r=t/u\ge1$. It starts at zero and eventually becomes negative. The sum can only increase then decrease, or decrease throughout. Its two endpoint values are zero. This proves the inequality.

Choose x uniformly within one advice class X and expose the sequence of B owners $Z_j$ in physical order. It determines x by counting, and conversely is fixed by x. Its entropy is $\log_2|X|$. Writer i's indicator vector $[Z_j=i]$ is determined by $x_i$ alone within this class, so has entropy at most $\log_2 B$. Sum these k entropy bounds. In their chain rule expansions further condition each term on all prior owners. By the inequality on the conditional distribution at each history,
$$
 k\log_2 B\ge\sum_j\sum_i H([Z_j=i]\mid Z_{<j})
 \ge\frac{k h(1/k)}{\log_2 k}\log_2|X|.
$$
Thus $|X|\le B^{\beta_k}$. Divide the $\binom{B-1}{k-1}$ possible inputs by this bound. Notice why an estimate using merely that the owner vector has k unary projections would be too weak. The indicators are *mutually exclusive*. The price comes from using that fact **conditional on each common history**. Full occupancy matters.

### A family of independent layouts

Given $r\ge2$ writers and integer radix q, build a fixed collection of $d=O_r(\log(2q))$ disjoint contiguous pieces with positive integer weights (sizes) totalling $T<q$. Permit a family of at least
$$
 \frac{q^{\beta_r}}{(\log(2q))^{O_r(1)}}
$$
allocations up to a constant factor, in which the *sum alone* of each writer's weights determines its own pieces. Thus all the vectors of sums are distinct and each sum fits one radix-q digit. For bounded small q the empty collection suffices with a changed constant.

Take d divisible by r. There are $J=\binom d{d/r}$ ways of giving one writer $d/r$ pieces. Draw the d weights independently from 1 through $M=2rJ$. For any two distinct equal-cardinality subsets, coincidence of their sums occurs with probability at most $1/M$, exposing an unpaired weight last. Fix an assignment of all d pieces giving every writer $d/r$. With probability at least one half, each writer's sum identifies its own set uniquely among *all* such subsets, by the union bound. Some fixed weights therefore retain at least half of the $\binom d{d/r,\ldots,d/r}\ge r^d/(d+1)^r$ assignments. Choose d as large as possible subject to $dM<q$. Since $J\le2^{d h(1/r)}$, this gives $d\ge(\log_2 q-O_r(\log\log q))/h(1/r)$, proving the estimate. Equivalently one can just choose such a d by subtracting a sufficiently large multiple of the logarithmic correction.

### Cover every vector, including the boundary

One large family does not establish the advice upper bound. Sorting the writers by length costs a constant number of bits at fixed k. Stratify the first $k-1$ lengths by powers of two $L_i\le x_i<2L_i$. There are only $(1+\log_2 B)^{O(k)}$ strata including order choices. Set $L_0=1$. For $1\le j\le k-1$ use a separate family as above on writers $j,\ldots,k$, with $r=k-j+1$ and $q_j=L_j/L_{j-1}$. Multiply that family's piece sizes by $L_{j-1}$. Take all products of allowed assignments. Each resulting variable part v has total T independent of the assignment. Its coordinate i is bounded by
$$
 v_i\le\sum_{j\le\min(i,k-1)}(q_j-1)L_{j-1}
 =L_{\min(i,k-1)}-1.
$$
By reading the mixed-radix digits each writer can determine all its own pieces from $v_i$. The product count P is at least $\prod_j q_j^{\beta_{k-j+1}}$ divided by a polylogarithmic factor.

A codeword within this stratum is a vector of fixed positive allocations b summing to $B-T$, with $b_i<2L_i$ for $i<k$. Allocate these as contiguous intervals, then the fixed weighted pieces. For each x in the stratum **all** the P possibilities $b=x-v$ are valid candidate codewords. There are at most
$$
 U=2^{k-1}\prod_{i<k} L_i=2^{k-1}\prod_j q_j^{k-j}
$$
candidates in total. Sampling with replacement among candidates, $O_k((U/P)\log(2B))$ trials suffice to cover every x in this stratum with positive probability. Indeed the probability to miss one fixed x is at most $\exp(-\text{trials}\cdot P/U)$, and there are at most $B^k$ vectors. The private part each writer decodes is simply $x_i-b_i$.

Finally $\delta_r$ is increasing. For real $r\ge2$ put $a=(r-1)\ln(r/(r-1))$, positive and increasing. Then $\delta_r+1=ra/(\ln r+a)$ has positive derivative since $\ln r+a>1$ and $a'>0$. Therefore
$$
 U/P\le(\log(2B))^{O_k(1)}\prod_j q_j^{\delta_{k-j+1}}
 \le(\log(2B))^{O_k(1)} B^{\delta_k}.
$$
Summing over strata still costs only an additional power of log B. The number of pieces across all the scales, including the bases, is $O_k(\log B)$ by telescoping. This proves the assertion. The strict locality gap follows from $(k-1)\ln(k/(k-1))<\ln k$ for $k>2$, which gives $\beta_k>k/2$. $\square$

The apparent conservation of placement information across different layouts is quite weak. The ability to wait for a *local* count changes the exponent. A single crossing of the physical seam can change it again. Sufficiently many visits to separate locations change it yet again. Conversely the information gain in the last theorem is cheap in bits but may cost increasingly many arrivals of data at different places. Which of these regimes is useful must be decided with the acquisition and the consumer included.

## 7. The sharp effect of spare cells

There is a simple general principle for removing slack. Put $F=1+B/(s+1)$ for a destination of $B+s$ cells, actual total B. For fixed k, with each writer knowing its own positive length, the coefficients for a full destination remain valid when $\log_2 B$ is replaced by $\log_2 F$. The additive constants stay bounded for one interval and one cyclic interval. For unconstrained placement the error is $O_k(\log\log(2F))$ and the construction uses $O_k(\log(2F))$ intervals. The same locality gap holds as F grows. Here the linear or cyclic order is arbitrary and the reader can use the occupied intervals. A reader requiring exactly one unbroken concatenation would have additional constraints.

For the upper bound round all lengths up to multiples of $g=\lfloor s/k\rfloor+1$. The total fits. The integer sum of the rounded lengths in these larger units is one of at most $k+1$ possible values and is $O_k(F)$. Include it in the advice, solve in those units, scale back and trim each allocation to its own size. On a circle use the whole destination as the circle and preserve the wrapping interval, if any, by inserting the unused final slack at a boundary between owners **other than** the wrapping seam. More explicitly, order the abstract circle with an origin at its given seam. If an owner wraps, extend the length of the ambient line at the start of its last interval, shifting this interval to the new end without changing its length. Only that owner needs to adjust anything. It can tell from its own assignment whether it wraps. If there is no wrap, leave unused cells at the end. This works also for three writers with a single allowed split.

For the lower bound restrict the inputs. Put $\Delta=\lceil C_k(s+1)\rceil$ for a sufficiently large constant $C_k$. Make all lengths equal to one plus a multiple of $\Delta$, apart from a common fixed correction on the last writer so that B is reachable. For example, give the last writer the residue of $B-k$ modulo $\Delta$ as its correction. There are $\Omega_k(F^{k-1})$ such vectors when F is large. Each writer has at most $O(F)$ possible lengths. For one advice class choose a subset of the physical cells, independently retaining each with probability $p=1/(4(s+1))$. Examine one vector x of the class.

* The probability that a retained cell was unoccupied at x is at most $ps\le1/4$.
* For any i and any two possible lengths of that writer differing by $j\Delta$, their address sets differ in at least $j\Delta$ cells, by cardinality alone. Thus they induce identical ownership indicators on the sample with probability at most $\exp(-pj\Delta)$. For the fixed $x_i$ there are at most two other lengths at each such distance. The probability of any collision involving this vector is at most $2k\sum_{j\ge1}\exp(-C_k j/4)$, below $1/4$ for a suitable constant.

Some ordered sample therefore leaves at least half of X with **no holes and private lengths still identifiable**. The sample need not be the same for different advice classes. Whether large or small, on the surviving part of this one class it has all the properties needed in the full-space lower bounds. The owner sequence identifies every length by its private projection and every such projection is still a function of that length. In particular the conditional entropy argument needs no equality between the length and the number of sampled cells. Restriction in order cannot increase the number of intervals or breaks. For a single linear interval the every-other-interval argument applies because all surviving owners are identifiable. If a writer has no sampled cell, keep a separate flag for its absence as part of the order pattern. Its projection is fixed empty and its length is then already known. These flags cost $O_k(1)$ bits. If the sample is empty there can only be one surviving vector. Applying the earlier class bounds with alphabet size $O(F)$ and dividing into the restricted population proves the result.

This counts information for disjoint final ownership. It does not eliminate the need to disclose the basis for the rounded *sum*. Reporting that sum may itself require a synchronization in an implementation.

## Reproducing the tests

The code in this directory generates a private build in an empty directory, using reference source at exactly b292a2add4cf6718ae054369fb510fead4fc6c84. No edits to that checkout. In particular make_ring.py generates an experimental sibling of placed.rs, retaining the original modes. The source pin includes the MIT and Apache notices. Use Python 3.11 or later, bzip2, Cargo and Rust. For these timings I used Rust 1.90.0 rather than the later project toolchain, and Linux on a VM supporting the Skylake instruction set. Specify any required CARGO_HOME and RUSTUP_HOME in advance. Run from this directory in a clone containing both cited Git commits. Use the verified 11,854,933-byte file as W. For rebuilding W from the public windows see [Interruptions](../interruptions/README.md#reproduction). Do not change the pin.

~~~sh
set -eu
here=$PWD
d=$(mktemp -d)
mkdir "$d/ref" "$d/seats"
git -C ../../.. archive b292a2add4cf6718ae054369fb510fead4fc6c84 src Cargo.toml README.md LICENSE-APACHE LICENSE-MIT | tar -x -C "$d/ref"
git -C ../../.. archive e8ecc0a7a3c5864a8fa1323295661f0cf540f3da research/composition-probes/loan-residency | tar -x -C "$d/seats"
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $W" | sha256sum -c
bzip2 -dc "$W" > "$d/plain"
echo "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf  $d/plain" | sha256sum -c
python3 -B placement.py
python3 -B make_ring.py "$d/ref" "$d/lab"
cp extent.rs "$d/lab/src/bin/"
(
  cd "$d/lab"
  export RUSTUP_TOOLCHAIN=1.90.0
  export RUSTFLAGS="-C target-cpu=skylake"
  cargo build --release --features pooled-division --bin extent --bin run_ring --bin cross_ring --bin ring_guards
)
b="$d/lab/target/release"
"$b/extent" "$W" "$d/plain" > "$d/ext.csv"
python3 -B credit.py "$d/ext.csv" "$d/thresholds.csv"
python3 -B permission_header.py "$d/seats/research/composition-probes/loan-residency" "$d/ext.csv"
"$b/run_ring" cases
"$b/ring_guards"
taskset -c 0-3 "$b/run_ring" "$W" "$d/plain" 3 4 8388608 10 O0A4P > "$d/main.csv"
for m in 1048576 8388608; do
    taskset -c 0-3 "$b/run_ring" "$W" "$d/plain" 3 4 "$m" 8 0PA4 > "$d/$m.csv"
done
taskset -c 0-3 "$b/cross_ring" "$W" "$d/plain" 3 4 12 > "$d/repeat.csv"
python3 -B ring_summary.py "$d/main.csv" "$d/1048576.csv" "$d/8388608.csv"
python3 -B ring_cross.py "$d/repeat.csv"
~~~

For timings and their precise orders use the preserved CSV files. Absolute VM times vary widely. O has placeholders of zero for the ring-specific measurements. The 3,4 in the harness invocations specify three workers and four copies. No cross-copy reuse. The layout measurement is a subset of the elapsed price and excludes the common magic finder. The original and new modes share a single executable for each comparison. The earlier standalone header census used default Cargo flags. Results for that computation should be identical. The generated ring source was formatted locally with rustfmt after generation.

The independent layout checks cover 210,514 interval layouts, all 608,685 triples through D=155 plus 45,000 large examples, all 15,374 translates on 1,114 sorted small vectors with one-piece digits, 50,000 entropy inequalities and five finite experiments with balanced pieces. In the r=3,d=12 example 31,500 of the 34,650 balanced assignments retained private recognition. These are tests of identities and constructions. They are not an experimental estimate of asymptotic entropy rates.
