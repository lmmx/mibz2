# A controlled loss and two reversals · 22:39–22:46

Same release path Overlap, Linux VM CPU 2, two experiments, K order rotated by block with an additional shift in the second experiment. First V, then X, then S preparations each time followed by T which gets its assignment from X. Re-initialize arrays each block and power. Preparation clock includes construction and initial checks in the methods, excludes deallocation outside them and excludes obtaining the logical unpowered relation g. This is a diagnostic for the size of the cost, with one reading per instance and no optimization, not an implementation competition. V obtains powered links directly from g. T not timed in preparation. One warmup delivery per method then eight measured deliveries per block per power, within-block orders balanced by position and predecessor. Verify every output against the checked bzip2 answer, the register rotations and 64-byte guard. 77,580 checked trials per execution. Results/one{0,1}.csv and .txt, one_checks.txt, src/one_time.cpp, one_stats.py.

**First readings.** Median thread CPU ms ×1 at identical output through emission. No preparation included.

| K | V dense 64 | T dispersed 64 | X XOR 32 | S scaled 32 | X/T paired | S/X paired |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,216 | 1,881 | 1,137 | 2,235 | 0.604 | 1.967 |
| 2 | 578 | 907 | 732 | 1,068 | 0.811 | 1.453 |
| 4 | 336 | 492 | 441 | 714 | 0.895 | 1.629 |
| 8 | 374 | 495 | 518 | 520 | 1.051 | 1.006 |
| 16 | 336 | 404 | 406 | 391 | 1.015 | 0.965 |

**Second execution.**

| K | V | T | X | S | X/T | S/X |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,266 | 1,917 | 1,177 | 2,308 | 0.614 | 1.949 |
| 2 | 587 | 910 | 739 | 1,080 | 0.809 | 1.458 |
| 4 | 344 | 496 | 447 | 717 | 0.895 | 1.622 |
| 8 | 377 | 494 | 513 | 522 | 1.043 | 1.019 |
| 16 | 345 | 407 | 415 | 397 | 1.024 | 0.953 |

X/T at one and eight reverses in every pair of both trials. X/V has the other strong reversal, from 0.930, 0.927 at one to 1.269, 1.276 at two. S/X almost two at one, only 0.965, 0.953 at sixteen. The directions in §205 survive, with intermediate non-monotonicity, but there is no big result in the absolute timings. At K=4 the V preparation 216 ms and X 2,188 ms dwarf the reading gains one could hope for at that interface. The fastest supplied V cell here still costs about as much as the entire paid Open inverse in the previous, different VM matrix §52. Real use with its own discovery, mask construction and orchestration included is implausible in this form. This is an argument for changing the mathematics used to *produce* memory, and whether to produce a discrete traversal object at all.

The result matters for which costs map from the theory to a physical computation. X and S make a task local to one readily issuable load at extremely different costs. A restriction just to one load, with exact matching of widths and an arithmetic implementation, fails to identify the smaller work. Whether the calculation is cheaper than sending redundant information varies with **other requests active at the same time**. The sign can change even at fixed data addresses up to width scaling, namely X/T. V/T is a separate indication of the much greater value of keeping locations that can be issued together close together, with precisely the same reader instructions. The tests do not distinguish cache from translation, instruction overlap, code generation or alignment effects. Most important is the disqualification by preparation even for the apparently cheap readings.
