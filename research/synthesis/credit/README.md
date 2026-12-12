# The scanner can give back a large permission before naming a letter

12 December · [D's i9 observation and question](https://github.com/lmmx/mibz2/commit/ee83361cb) · [Plan](PLAN.md)

An admission, a compressed end, an output length and a release are four different permissions. Reading **only the run effect** of the codes can turn an admission for a possible large job into one for a small job, before binding any move rank. At eight ordinary places, one extra small allowance is enough to give exactly the admissions of a ninth full place on the pin. At 32 places the main importance would instead be the capacity freed. There is hardly any elapsed time left to gain from this mechanism at the original width in D's timings.

## Certificate

[Small cover](anonymous.cpp) and [all blocks](offer.cpp). The scanner knows the block alphabet. Let b be its largest byte. Require the usual legal-header and nonrandomized block path. Project the Huffman entries onto length and one of four roles, RUNA, RUNB, ordinary, EOB. An entire subtree having one length and one role can give this effect without resolving a name. Retain the selector countdown. At an ordinary position add one to N and reset z to one. Each digit u adds (1+u)z and doubles z. At EOB the bit end is exact, and so is N, the raw BWT size. This counts leading and trailing repeat digits. Cap N by the actual block limit, test the true end and refuse a missing EOB or an excessive weight. This fixture implementation takes a correct header, payload address and guarded view, and checks its result against the full parse. It does not implement malformed-input recovery.

Define U = N + ⌊N/5⌋ max(0,b−1). Every completed RLE1 token of four equal bytes and a count replaces five positions by at most four plus b positions. These tokens are disjoint. The bound even covers a repeated short orbit. Use at most 20 declared selectors as an initial gate, then require 0<N and U≤32,768. No need to assume byte alignment, use the final size, or know the occurrence permutation. The guard can also run on the scanner's real decoded symbols. In that version a second entropy read is unnecessary. The anonymous experiment demonstrates the lesser observation alone and does not pay to provide the remaining symbols to the worker.

* [One copy](case.csv) has 198 blocks passing this gate, 8,295 symbols including EOB, 1,614 digits, N totalling 8,895, U totalling 214,933, actual output 8,892. The maximum U is 30,573 and the maximum symbol count 845. The [projection](anon.txt) tests 26,141 individual bits of 35,626 payload bits, besides the header and table setup. These are decision bits. Machine loads may cover many more. Full block count comes from the fixtures, with no assumption on the number of small neighbours.
* [A 39-byte counterexample](tiny.py) has one selector, sixteen symbols and output 2,088,960 bytes. The only byte is 251. The marked cycle has length one. Every group of five raw positions becomes 255 bytes exactly. [All four sizes](tiny.txt) reproduced with libbz2 and the stock decoder. Even 38 bytes and a single selector can give 32,640 or 65,280 final bytes. A short header and a tiny bit extent alone would not suffice.

## Rights, including before classification

Let W be ordinary allowances and K additional small allowances. Each block is still scanned once under an ordinary allowance, issued immediately, checked and taken separately. After scanning, replace its charge by a small one if certified. Permit **reassignment of accounting**, leaving data stationary. Sets of outstanding jobs are admissible when their count is at most W+K and the number requiring ordinary is at most W. Necessity is direct. For sufficiency assign each large one an ordinary allowance, then assign any remaining jobs to the other allowances. At the next possible start make both tests with a hypothetical new ordinary job. The scanner must therefore pass two barriers. From zero-based job i it needs the ordered take of i−W−K and the ordered take of the W-th most recent previous large job, if those indices exist. Newly available capacity after classification can benefit the very next scan. If an oracle gives the classification before reading, the second barrier can be dropped for a small job.

For any target in-flight horizon H, look at every suffix of length at most H−1 **just before a scan**. The minimum number of ordinary charges preserving all H-slot admissions is

    1 + maximum number of large jobs in such a suffix.

An ordinary charge is required even at a small launch. These suffixes are all that can remain untaken in order. Conversely one can delay the earliest take in the maximising suffix so that the whole suffix is still outstanding, proving necessity for possible outstanding sets. The claim is with respect to the class promises and admission rule, without extra byte caps. On the ×4 sequence the longest ordinary streak is seven. Hence 8+1 and 9+0 give the very same admissions on **any service trace**. This goes beyond a sum of waits observed at small indices. The equality is data-specific, with fallback to waiting on any other input.

For unequal sizes the exact vector of accounting allowances is also simple. Include one fresh worst-case job. Sort previous outstanding requirements high to low. The j-th largest needs at least j allowances of at least that size. Matching in order suffices. Take componentwise maxima over suffixes. Given a fixed number of ordinary allowances, any previous jobs in excess of the spare ordinary count must fit in the side storage. Choose the cheapest required number from that suffix. This minimizes every sorted component and the sum. The maximum of the sums can be smaller than the sum of the maxima if a shared byte reservoir can be recharged. [Exhaustive checks and profile](envelope.py) · [Receipt](envelope.txt), 8,262 family/capacity comparisons.

| H | Necessary ordinary | Side allowances | Least sum bound on side payload | Equal side bound sufficient |
|---:|---:|---:|---:|---:|
| 9 | 8 | 1 | 5,107 | 5,107 |
| 16 | 14 | 2 | 1,794 | 1,401 |
| 24 | 18 | 6 | 6,945 | 2,467 |
| 32 | 22 | 10 | 10,137 | 3,753 |

The last two columns count 2 bytes per symbol including EOB plus U for each charged small job. For H=32 even charging another 336 bytes per eligible job, 22 ordinary plus ten 4 KiB allowances suffice. This is the independent threshold check at the bottom of the receipt. The added charge is illustrative. There is no assumption that ten physical buffers assigned irrevocably have the same property. All tiny items could remain in small allocations, reserving some against ordinary credits. A real implementation also needs owner records, queue slots for **all** live jobs, worker scratch, alignment and any live caller loan. In particular the stock scanner reserves MAX_SYMS on reuse, including on very small blocks. Compacting or changing that storage is a separate operation. No resident-memory inference from this table.

## Reuse D's prices

[Offline model](credit.py) · [All curves](traces.csv) · [Reduction](prices.txt). Use the verified paid trace bundle of [D's experiment](https://github.com/lmmx/mibz2/blob/ee83361cb/frontier/deltas/2026-12-12-release-envelope-readback.md). Reproduce the original price extraction and compare our lower bound and feasible FIFO model exactly at K=0 on all 16 traces. Use the same scan, worker, reader durations and drop input waits in all variants. Slot release is on ordered take, before consuming the loan. For the two barriers take the later release. All other equations are those of D. Independent reader order and checks, jobs and worker count remain priced. This model changes only what may start. Scheduler overhead, clipping to another ready-byte constraint, classifier cost, memory changes and effects on the observed local durations are omitted. It is a counterfactual and **has no new machine timing**.

Median model FIFO return in ms over four ledger rounds. Savings are medians of paired differences in ms. C is the original decoder and T the tour. The hypothetical classification before a scan is shown for eight extra small charges. A full extra grant is an ordinary allowance.

| Source | Base | +1 small | +8 small | +8 known in advance | +8 full | Saving +8 small |
|---|---:|---:|---:|---:|---:|---:|
| C8 | 304.192 | 272.679 | 190.915 | 190.183 | 179.508 | 113.183 |
| T8 | 272.723 | 242.907 | 174.472 | 173.998 | 165.861 | 98.251 |
| C32 | 153.336 | 153.214 | 152.826 | 152.826 | 152.826 | .786 |
| T32 | 153.624 | 153.594 | 153.481 | 153.481 | 153.481 | .108 |

With a hypothetical 500 ns extra scan per small job, T32's paired saving is **−.288 ms**. Actually erasing all 792 small jobs and their scan time would give 10.049 ms paired in T32. Erasure is neither achieved nor an admissible decoder. Classification can nearly recover the narrow permission without affecting the much larger live scan charge at 32. The relevant target is 83.88 ms. The next useful change must address the expense or concurrency of input service or the jobs themselves.

Run `bash research/synthesis/credit/replay.sh "$data" "$scratch"` after [fixture recovery](../diagonal/replay.sh), using absolute directories. The script reads the archived ledger by digest. To add the decode check to the synthetic examples pass a stock [pool test executable](../move_reader/README.md) to tiny.py.
