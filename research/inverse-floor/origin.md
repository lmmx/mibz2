# A destination that is too late if it exists in full

12 December 2026. This is an obstruction to one **architecture** and a construction on the other side of it. The service vector is fixed from the [actual pointer-order program](permutation.md). Prices and all conclusions below are conditional. Keep the registered 44.1778 ms and the exploratory 26.2079 ms in [their own physical experiment](physical-island.log). Neither was measured here.

## The question backwards

Fix ten worker clocks, two output loans per worker and one independent ordered reader. Use [the same 933 groups and actual service costs](delivery.md) with a deadline D of 411,431,400 ticks per lane. Even with the program already present, the smallest integral reader rate B that can finish is 11 bytes per tick. Now give the producer all the needed numerical answers but insist on writing them. Can the original rate survive?

| Additional requirement | Minimum whole B | Feasible finish | Margin |
|---|---:|---:|---:|
| No placement charged | 11 | 411,428,117 | 3,283 |
| Complete program before each group | **12** | 411,420,966 | 10,434 |
| Program may arrive during use, output writes on the same port | **11** | 411,428,800 | 2,600 |

Completions are witnesses. The rates are sharp within the following assumptions. They have no general force for bzip2. In particular, these are separate counterfactuals with equality of the underlying service vector imposed even when actual traffic or cache contents would change it.

* Each worker can issue one ordinary contiguous store of at most 32 bytes every tick, even during route service. It can help any other worker. Supplies are instantly available. All computation, source reads, delay from store to load, cache interference, compressed discovery, ordering the supplies and checking the result are unpriced. The final row charges actual output stores as well. No worker other than the ten can issue construction stores. The reader is separate.
* Every active slot requires the actual numerical pointer for the selected route. A relative location is the same rank line at the fixed origin of its table bank. We allow arbitrary slot assignments within that line. There is no page aliasing, free remapping, DMA, index translation, different mask, previous resident source in the required layout or direct execution of a value before it has a memory location.
* For the launch test all banks start blank at time zero. We can even grant target line zero. There is a second test below allowing free arbitrary initial contents. A complete program means the requisite pointer values for the whole large block exist before the first service of the group containing it. One group per worker at a time. The fixed early tiny blocks cannot act as a long free head start.
* The timing test uses the 4/12/36-cycle trace, with the CM residence assumptions and ideal initial hits interpreted as reservations for prescribed line identities. This is a model of issue slots under a fixed response trace. Real stores would change cache and translation state.

## Two necessary cuts in time

For the 932 full groups J (all except the final 60-byte group), sum of service is W = 4,109,761,504. The last ten members of J force a [suffix charge](delivery.md) of 4,500,079 at B=11. The last group's read cost is **included**. Thus across all ten lanes the cost outside the service before and among these full jobs cannot exceed

    10D − W − suffix = 52,417 ticks.

This applies even with unlimited loans. It is much stronger than dividing 838,800,784 by the mean rate. The earliest and latest jobs matter together.

Call a required line address t present in a source line h with multiplicity m if m of the latter's distinct pointers point into t. Across any set of jobs, at least the maximum such multiplicity for (h,t) has to exist at some time. Add this quantity over t. This counts word incarnations, even if a distinct slot permutation is chosen at every use. Each physical word, until changed, can serve just one numerical target line. Overwriting a word can create at most one additional incarnation. A 32-byte unaligned store can intersect at most **nine** words. Count incumbents only for the first copy and even allow them to be reused free by all following copies.

**Arbitrary prefilled banks.** With h banks subtract 16h from each original source line's count and clamp at zero. We have essentially given every rank line its own best initial contents. Recompute the multiplicities from L and the granted rank mask and check against the actual file. The [result](compulsory.txt) before subtracting anything is 67,706,681 word incarnations, over all original source lines. With 20 prefilled banks at least 49,771,916 new word values are still needed, or **5,530,213 issue ticks** even with nine per store. With 30 banks the cost still exceeds the entire margin before any reader cost.

These costs count fully against the 52,417 only when the store does not overlap any work of J on the same lane. The charges can be combined even if the store prepares another lane's work. All necessary first-copy stores must finish before the entire reader suffix following that copy. To see this formally, for any added early operation ending by D − T, replace each last-job suffix charge by its minimum with T. Its finish and the last service on the same lane are now both before the charged tail. Here T is at least each of the ten smallest charges. At 20 banks at least **99.052%** of the compulsory issue price must therefore overlap or be eliminated by a change of mechanism. At 12 bytes per cycle this is 92.27%. See [the sensitivity table](opening.txt). This establishes a dependence of acceptable overlap on delivery. It does not imply that all this overlap is physically possible.

**No helpful program at launch.** Now allow arbitrary overlap of all stores with later work. For each large job form the multiset of pairs (source line, target line), discarding target zero. Use all 233 large originals. A multiset union across a subset is a lower bound on the number of word incarnations needed before the subset can have started. The minimum demand for one job is 306,620. For two take the minimum of the sum less intersection. For three subtract all three pairwise intersections, ignoring the nonnegative triple correction. The [pair matrix](opening.tsv) gives 601,201 for two jobs and a lower bound of 899,918 for three.

Before j workers can have started full service, at least ceil(j/4) distinct originals must have been launched. This permits reuse of the same data for every copy, while keeping the stipulated service costs. All ten ports together can touch at most 90 word positions per tick. Thus the first through fourth workers to start each lose at least 3,407 ticks, the next four at least 6,681 and the last two at least 10,000. An unused worker can be charged the same initial delay and an unused tail. These disjoint losses at the beginning sum to **60,352 worker ticks**. That exceeds the entire 52,417 even granting every later operation perfect overlap. No demand for permanently partitioned private stores, a particular dispatch order or deliberate serialization of a construction pass enters this proof. It requires a complete, concretely addressed program before launch.

## A schedule above this threshold

At B=12 stripe the first program on each worker across all ten store units, one program at a time in order of the first group on that worker. Deposit both aligned halves of all active lines, even those used only once. Charge 53,740,616 actual stores across the workload. The first ten programs are ready at tick 55,146. Each subsequent program is prepared in a second bank by its own worker during the current service, delaying that preparation until the initial stripe is finished if necessary. Compactly provision each group with the large block at its fixed bank origin and any small tables separately. At most 3,604,800 bytes of table space plus an output of up to 900,998 bytes per group. Two banks and two loans per worker. No need to write unused holes. The longest preparation after launch needs 70,064 issue ticks. The shortest service of a preceding large group is 2,866,776 ticks.

The [assignment search](stage.py) accounts for the release time of each lane when exchanging jobs. A [separate interval check](check_stage.py) counts every store period, verifies the loans, ordered reader and no early reuse of program space. The span-two exchanges with initial group order give 301,741 worker ticks of startup, zero loan waits and completion 411,420,966. [Receipt](check_stage.txt). The store charge is a modeled issue action with supplied values. The timetable is not a measured machine occupancy.

## Only one future request, then none

Suppose that when a request starts, the next new line's two halves can already be supplied if that next request needs it. The first line of each block costs two ticks before launch. Place subsequent new lines in the first two ticks of the preceding response, which lasts at least four. Reuse a single program bank. At the end of each response actually decode that response's spelling and RLE1 effects. Queue a 32-byte store for every full chunk and then one store per set bit of the residual length. Serve that queue FIFO on the same store unit and drain the remaining writes at block end.

On the actual pin the [executed simulation](just.hpp) needs at most four pending stores and 19 bytes at any time. 53,740,616 program stores and **560,086,168 output stores**, 838,800,784 actual output bytes. It verifies the message, CRC and fold, with those instructions outside the timing model. Across the full independent replays using either the original first-contact costs or warm replacements there are only two extra ticks plus zero to two drain ticks per block. B=11, original dispatch, 411,428,800 ticks. [Results](just.txt). Waiting until the addressed request itself before starting every fresh line would add two ticks 26,870,308 times. In the original model a single port writing the whole list in ascending or descending numerical order, even choosing the best cyclic origin per block and ignoring output, needs at least 47,530 ticks of preparation before every full block to avoid stalls.

The next-request grant itself can go. A [list made using only a short prefix](advance.md) permits exactly the same completion without disclosing future addresses at run time. This is a substantially different construction condition from preparing all the answers before starting. It still does not acquire the line contents economically.

## Reproduction

Continue from [permutation](permutation.md) using Python with NumPy and the binary scratch files produced earlier. The large output files in the ignored target directory do not belong in version control.

```sh
./compulsory.sh && python3 compulsory.py
./opening.sh && python3 opening.py
python3 stage.py && python3 check_stage.py
./just.sh && python3 just.py
```
