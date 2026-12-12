# Two payload bits and two orders of completion

12 December 2026. A follow-up to [the three-position test](three.md). There are two exact **model** thresholds here. A tiny change in the addresses doubles the required ordered reader speed from **7 to 14 bytes per cycle** in whole units, even when both routes fit the work budget. This is a conditional result about these service vectors and this contract. No new i9 measurements.

## What the next address can carry

On x86-64 a 32-bit effective address with a scale of four on a register discards the top two bits of the register. Place a 4 MiB table in the low address range. A load using an index tagged in those bits gives a new tagged pointer directly usable in the next load. This does not require charges for masking in the recurrence. The instruction itself may have a different latency, especially relative to the four-cycle L1 assumption.

[Actual instructions](locate.asm) and [control](locate.cpp). Check an 8 KiB permutation at every prefix and at 4,096 repetitions. Check the actual cycle and all addresses on the 431-block trace. The Linux control reserves eight MiB below 2 GiB, maps the same private-to-process four MiB file twice inside that reservation, charges no setup in the dependent loop and exercises one more bit by selecting a view. The actual single-view receiver below uses an ordinary anonymous low mapping. Neither replaces a pre-existing mapping.

| Pointer-only control | Distinct 4 KiB pages summed by block | Peak | Matched VM ratio |
|---|---:|---:|---:|
| plain index | 203,163 | 879 | 1.000 |
| 32-bit address | 203,163 | 879 | 0.996 |
| two bits in high positions | 203,163 | 879 | 0.982 |
| above plus view chosen by low length bit | 307,410 | 1,550 | 1.013 |
| above with hash-selected view | 403,906 | 1,758 | 1.048 |
| ordinary mask on CM13 | 203,163 | 879 | 1.054 |
| absolute byte pointer | 203,163 | 879 | 1.013 |

Ratios to plain in [three shuffled repetitions](locate.txt), median individual ratios over jobs with at least 2,048 visits. Warm traversal before each timing. VM only and noisy. The low length bit switches a mere 1,405,802 visits to the other view. It still increases the page count by half. Distinct pages in the *address sequence* measure neither TLB misses nor additional physical backing. No inference about spelling, CRC or wall performance from this control.

## A complete single-view test

[Format](carrier.hpp), [Linux receiver](carrier.cpp) and [receipt](carrier.txt). Keep two high bits per slot in one 64-byte line, giving a shared 32-bit header. A vacant slot additionally carries 30 bits. Reorder the outgoing transitions within a line and point incoming transitions to the recoded slots. The order of visits in the message is unchanged.

1. Extend each spell of length d to the entire interval of 24-bit triples consistent with it. If the intervals intersect, put any member of the intersection in the header and use the last eight bits to carry the lengths. To do this put all length-one records first, followed by length two and then length three. Pad the final group to 16 slots. The two cuts have just 153 possibilities.
2. Otherwise the same interval test gives the longest shared prefix. For k at most 15 give the header byte one of 90 tags for k, shared prefix length 0 through 2 and choice of raw or repeated suffix coding. Two nibbles record the length-one and length-two counts. Store the common bytes and any longer suffixes in the remaining 16 + 30(16 − k) bits. The repeat code spends one bit on each subsequent suffix of the same length and omits it if equal.
3. If the spelling doesn't fit, peel the shortest sufficient prefix or suffix of observations in sorted-rank order into an extra physical line. At most half need move. Eight slots of arbitrary triples plus counts fit easily. Recompute all recoded pointers after choosing all slots. The pin needs at most 56,504 lines per block including empty lines. This changes the original requirement of a specific line for a rank, so use the split prices separately.

Only 38,518 of 6,713,291 original active lines split. Only 46,040 of 71,751,214 steps move to different lines. The others use their old line, possibly a different slot. 66,109,832 visits use the common convention. The evaluator uses the actual address instruction, gathers the header in the original response, spells the message, expands counts, computes CRC and hands off the output. Every slot and address was checked against the original lap, the block checks were challenged and the consumer fold matches. The producer uses the marked-mask grant and the dense CM13 construction. The compiler and emitter are research witnesses. The observed per-copy VM costs after that dense construction were 1.832 s packing, 2.144 s materializing and checking and 14 ms reading. The program and block descriptors cost 841,303,668 B per copy with 432,115,776 B of active lines. The work model gives away acquisition and the off-chain instructions. The program is far from an implementation of the target decoder.

## An additional obstruction after pricing the route

Keep the service prices in [CM13](room.tsv) and [CM15](carrier.tsv) fixed. Take four copies, 1,724 blocks in order. Stop each group after reaching 450,000 pre-expansion bytes or at end. The same groups result if counting decoded bytes on this pin. This gives 933 jobs. Each must run on one of ten workers in the order assigned to that worker and takes the sum w of its component line service costs. The first job can start at time zero. Two output buffers per worker. A single separate consumer takes ready groups in order, costing c = ceil(decoded bytes / B) cycles per group and releasing that group's loan only at completion. Infinite independent resources for everything else, including notifications. Within this contract the limit D is 411,431,400 cycles per lane. This is 83.88 ms at the stated 4.905 GHz.

Let T(i) be the total consumer work from i through the final job. For **any subset J** let R be the last k members in original order, with k the number of workers. If J contains at least k jobs then

    k D ≥ sum(w(i) for i in J) + sum(T(i) for i in R).

For each worker choose the job of J it finishes last. If that job is i, all its J work fits before D − T(i). Even unrelated jobs and out-of-order processing on the worker cannot increase this allowance. A worker with no jobs of J contributes zero work, so can be charged any unused suffix price at most D. The smallest possible sum of k distinct charges is on R. This proves the claim even with unlimited buffers and instantaneous signals. A full reader finish time at least T(1) is implicit. Also every w(i)+T(i) must fit individually.

The best subset certificate is cheap. Scan a cut backwards. Include all earlier jobs and take the k largest w+T from the suffix. Every such set is allowed, and adding all jobs before the first of the k selected final jobs cannot hurt. There are stronger constraints for particular assignments. We need only this one.

For these trials omit just the tiny final 60-byte group from J. Its reader price still appears in every suffix. Thus the last ten large groups' reader prices have coefficients one through ten. The final tiny group has coefficient ten too. The table gives aggregate work of J, allowed aggregate slack and minimum charge from the consumer. All entries in cycles.

| Route | B | Work | Allowed | Required | Necessary finish |
|---|---:|---:|---:|---:|---:|
| original | 6 | 4,107,137,808 | 7,176,192 | 8,250,116 | 411,538,793 |
| original | 7 | same | same | 7,071,527 | 411,420,934 |
| split | 13 | 4,110,763,312 | 3,550,688 | 3,807,768 | 411,457,108 |
| split | 14 | same | same | 3,535,777 | 411,429,909 |

The transfer of only 0.0642% of steps to another line used roughly half the slack after the original service proof. In a comparison with zero read cost, aggregate work moved only from 83.734 to 83.808 ms. The lower certificate exposes a different physical consequence. These rates are relevant even if a much slower consumer could handle the *mean* rate over the entire interval.

## Two upper witnesses

[Reverse scheduling](reverse.py) assigns the full groups backwards. Each worker's first reverse job starts at its consumer suffix length. Give the previous job to the worker with the least reverse load. Append the tiny final group to the lane of the last full group. Exchange jobs in pairs within four positions of one another before the last ten full groups, minimizing the sum of squares of the adjusted final loads until no improvement is possible. Run the actual two-buffer recurrence on this assignment. The square objective alone would say nothing about loan reuse.

[Event verification](verify_reverse.txt) reconstructs intervals independently of that optimizer, preserving worker order and all reader constraints. At B=7 the original finishes at 411,421,812 cycles (83.878045 ms), at B=14 the split finishes at 411,431,060 (83.879931 ms). No buffer waits in either schedule. The lower and upper witnesses settle the minimum *integer* rates for this instance. The latter schedule has just **340 cycles** of slack. At width 128 the optimizer achieves tighter balance in the nominal loads yet introduces over 330 million worker wait cycles on each route. A resource becoming available at the right time matters independently of total work.

This test idealizes lane placement, activation, cache coexistence, expansion, validation, and supply. Using a spare consumer execution lane alongside ten workers on ten physical cores requires new evidence. In the separate [island i9 measurements](physical-island.log) dividing bytes by wall time outside receive waits gives a scale of 3.94, 6.86 and 6.69 bytes per assumed cycle on P, F and S. This includes substantial unrelated work and does not upper-bound the consumer. P at 44.1778 ms is the registered result. F at 26.2079 and S at 26.4819 are exploratory. No one of these numbers is a calibration of the new route.

The theorem points to ways out. Start an ordered take before whole-group closure, consume unordered when the actual contract admits it, change the final jobs or provide more than one independent route per job. This is also a test for proposals to cover acquisition by concurrent emission. A separate window of useful work late in a job may be worth far less than its nominal duration.

## Reproduce

Continue from [three](three.md) on Linux x86-64 with working low-address anonymous mappings. Keep the CM13 and selector scratch files. Assertions are required.

```sh
./credit.sh
./locate.sh && python3 locate.py
./carrier.sh && python3 carrier.py
python3 dispatch.py
./handoff.sh && python3 last.py
python3 reverse.py && python3 verify_reverse.py
```
