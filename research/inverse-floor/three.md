# How far must one answer reach?

An inverse design example on the marked Wikidata ×4 workload. The result is a conditional threshold of **three** and a warning about its interpretation. It is not a new i9 wall time. The earlier registered hardware result remains **44.1778 ms** on P. F and S at 26.2079 and 26.4819 were exploratory.

## Ask the machine first

Fix the original sorted rank space. At most ten jobs at once, one serialized sequence of line answers per job. On visiting row x one needs an answer from line floor(x/16). Each 64-byte line contains 16 four-byte slots. A successful answer pays 4, 12 or 36 cycles in the [private residence model](residency.md). Initial residency and subsequent replacement are free to choose, fully associative with bypass. Private unions of 512 and 4096 lines per active chain. Unlimited third tier. Separate address spaces across simultaneous jobs. Compare a total budget of 4,114,314,000 cycles, derived from the 83.88 ms target at 4.905 GHz. For numbers in ms below divide the work by ten and by that frequency unless a particular schedule is specified.

Let a single reply cover up to w consecutive raw positions, nominate the next address, and supply the letters. Even allow arbitrary suppressed positions between replies, doing no work for acquisition, closing the lap, arithmetic, checking or emitting the result. Retain at least one real address in every full w-position window. This relaxation is generous at both ends.

* w=1 costs at least 331.667 ms in the model.
* w=2 costs **at least 105.1768 ms**. Even if every double answer need pay only one visit of the oracle's choice.
* w=3 has an explicit route and actual same-line spelling, **83.73370 ms** of ideal service. A schedule using fixed groups of 320 jobs fits at 83.87187 ms. There is no spare margin for even one more serial cycle per step.
* In the same screen a uniform fixed stride of three costs 119.1334 ms. Starting at the best phase separately per block gives 119.0798. Four fixed gives 90.0222 ms, variable four 78.8054 even before deliberate synchronization.

The answer changes when the machine changes. Interleaved paths, a different line permutation, background acquires, cached instruction sources or a different response count can escape this test. No independent stage times are added here. The true physical question is what can execute concurrently with the next line request, what it displaces and which obligation is on the serial recurrence.

## Why improving the prices alone cannot separate three

Use the [certified per-position prices](residency.md) at the end of CM5, after rounding down. In a marked order the cheapest possible retained set with step bound w has a shortest-path recurrence. Give position −1 price zero. At i add its price to the minimum of the last w answers. Charge zero for the terminal position n. Subtract the fixed rent allowance per job, rounding the lower bound up to whole cycles. Also require four cycles per retained position and at least floor(n/w) positions. This proves the two-position obstruction. Re-evaluate actual cache work on the selected subsequence to get a separate upper witness.

For three, this gives 60.0537 ms below and 106.1090 above. The following problem affects **every** price vector derived from nonnegative time rents in that way. Give the entire original trace w times the private capacities. Take one w-th of every observation and of every holding interval in its optimum. This fractional trace respects the original capacities and covers every w-window. Equivalently for a linear support of the priced line costs, compare all w phases separately. Their total position price is at most the work of the full trace with enlarged caches plus the prices of those w times larger occupancies. Take the mean and subtract the original rent allowance. Even independently pricing the covering constraints cannot defeat the fractional construction, which meets each of them with equality. A price proof with integer coupling between different positions or incompatible choices of layout may still do so.

The enlarged-cache computation gives an upper limit on this **proof method** of 77.10756 ms at w=3. It prompted a change of direction. Can several references to the same line avoid splitting across three different phases?

## Synchronize, then move a few landing points

On a single marked path take every row x with 40x<n, plus the primary, as a forced start. Work backwards starting immediately before a virtual terminal. Take every third row encountered, starting the count again at each forced start. Each answer now covers one to three positions. Wherever two suffixes share the same future reset, they agree on the phase leading into it. This uses lexical geometry for locality **without** relocating any rank to another cache line.

The rule comes from a pilot on 24 jobs. A separate census on the entire pin, including those jobs, gives 84.88935 ms. This is a deterministic witness search without statistical generalization. At threshold 64 instead, active line count falls from 13,025,214 in a fixed phase to 6,329,000 per copy even though more rows are queried. Different families gave different density and dispersion. The line-divergence resets tried here were poor. A compact table that packs the selected ranks from different lines together reaches 78.612 ms on a letter-based rule but changes the problem. See [phase](phase.txt), [pilot](align.txt) and [full](align_full.txt).

There is a dual to the earlier universal lower prices. A **current feasible schedule** provides additive upper prices and hence a descent step.

1. At a private capacity split every line's visits into episodes starting with a miss or with a preloaded hit and continuing through consecutive hits.
2. For every miss-led episode that has at least one subsequent hit, pay one constant miss. Permit all positions of that line inside the occupied interval for free. For a preloaded episode do the same from job start, with no constant fee.
3. For all other potential visits, including isolated misses, pay one per query. This is an upper bound on a new schedule. Delay a paid fill to its first new use inside the corresponding episode, or omit it altogether. Leave gaps free and use bypass elsewhere. Residence never increases.
4. Add 4 per query and combine the two upper prices with weights 8 and 24. Equality holds on the incumbent. The two upper schedules need not be nested, since the new trace has simultaneous nested optima.
5. Solve the same shortest path with these new weights, this time requiring the true primary. Actual work cannot increase. Reversal preserves the optima, so a schedule computed in reverse also gives upper prices, sometimes quite different ones.

A first pass from 40x<n gives 83.964302 ms. Applying a reverse one next gives 83.734293. Repeat both forward, both backward, smaller forward, larger forward for three cycles. At the end the single fixed rule has 71,722,947 queries per copy and 83.681412 ms of service. This is an extremely expensive way of selecting ranks. It is not part of the timed decoder. [Correction](incumbent.hpp), [small tests](incumbent_test.log), [four orientations](reflect.txt).

## One real line can carry the answer

[Encoder and receiver](room.hpp). The encoder receives L, the primary and a rank selection. The initial mask is supplied, 26,213,421 bytes per copy if packed separately by block. In the experiment the expensive selector uses the true route. After the grant, the producer constructs Ψ from L. For every rank compute the cyclic prefix of three letters from its next three images, reading their L values. The next selected rank is at distance one to three. Monotone renumbering within each line keeps every line address unchanged. In each 32-bit slot store the next rank **after** this within-line renumbering in bits 0–19, and the distance minus one in 20–21. A shared two-bit mode is available at the top of word zero.

* When all prefixes agree, keep the common 24 bits in words 0–2. An incomplete last word is harmless since only the indicated length is emitted.
* When the maximum minus minimum is at most 255, keep the minimum and pack the remaining differences in ten-bit fields beginning at word 3. Prefixes are lexically monotone.
* With at most ten occupied slots, each gets its first byte directly. The last twenty bytes of the line hold ten pairs for the other bytes. With more than ten slots this mode is still valid if every step is of length one.
* For up to five distinct triples use a rise mask and five 24-bit payloads within the same line. A population count selects the triple.

If none applies, select the successor of every longer step **in that line**. Recompute until stable. A repair adds positions and never removes them. The all-selected limit always fits. At most four sweeps on the pin, 28,267 added visits, no exceptions or external dictionary. The compiler uses a complete dense Ψ, auxiliary arrays and a provisional mask. The program is not self-acquiring.

Of the 71,751,214 final visits per copy, 65,759,675 take the common mode and 68,274,767 have length three. All 40,439,420 first-level and 17,344,344 second-level misses in the service model are recalculated. The full table plus start and length costs 838,836,792 B, of which 429,650,624 B are lines actually used (6,713,291 lines). Four copies would provision 3,355,347,168 B and reference at least 1,718,602,496 B of distinct line identities with separate addresses. The service test gives away this supply. Neither figure measures DRAM traffic. Building blockwise can keep part of this live on chip.

A second receiver in [safe Rust](singleline.rs) verifies the serialized programs, all addresses and returns, every raw letter, every output byte, ordinary block and combined stream CRCs across twelve streams and the consumer fold. The direct scalar implementation on the VM took about 6.21 seconds per copy in the constructor from L plus grant, 1.69 seconds in the materializing emitter and 16 ms in the reader. Individual instrumented observations. [Receipt](room.txt), [independent receipt](singleline.log).

## The meaning of the threshold

The 83.73370 ms price has only 7,176,112 cycles of aggregate slack over 287,004,856 dependent visits. **0.025 cycles per visit.** One extra cycle along every address recurrence would give 89.58497 ms even before pricing the other operations. Routing in strict FIFO order in the ideal service model gives 84.06825 ms with up to 28 live jobs assuming instant ordered take. Longest-first dispatch alone is also slightly too slow. Order by decreasing service within each successive group of 320 jobs, assigning to the least loaded lane. The resulting nonpreemptive schedule fits its pure work budget with 39,896 cycles left on the busiest lane. It grants the scheduling information and all permissions. No actual CPU speed follows. A mathematically sufficient physical unit here is a line response, while the critical issue in realizing it is how to use a word from that response as the next address.

## Reproduction

Continue after [residency](residency.md). Use GNU C++20 with OpenMP, x86-64 BMI2, AVX2 and POPCNT, Python and the local Rust research library used by the other checks. Keep several GB free in the ignored target directory. The tests concern valid full marked laps on the pin. Periodicity, adversarial input handling, randomized blocks and production memory safety require separate policies.

```sh
./radius.sh && python3 radius.py
./capacity.sh && python3 capacity.py
./phase.sh && python3 phase.py
./align.sh
./incumbent.sh && python3 incumbent.py
./reflect.sh && python3 reflect.py
./pressure.sh && python3 pressure.py
./room.sh && python3 room.py
./singleline.sh
```
