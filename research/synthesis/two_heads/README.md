# What can two address registers actually buy?

[Question](PLAN.md) · [rotation law and charges](../rotate/README.md) · [D’s original replay](https://github.com/lmmx/mibz2/tree/58b3dd62a/research/composition-probes/rank-issue-lead)

The ability to permute the answers changes which lane issues the next request. On paper it even improves the square. **The supplied physical reader reverses the improvement.** The abstract relations are useful as controls for deciding to stop investigating freely selected switches. They do not establish the cost of building this program from compressed bits.

## Solve the allowed schedules

Two initially available registers, one request per tick, chronological issues with given positive response times. Each issue writes back into its own register. A change of register between i and i+1 is a switch in the rotation law. The last switch can affect the cyclic binding without affecting the issue times. Giving the two initial addresses makes this an exact description of the ordered two-register schedules in the model.

* For the earliest issue at every index, use the next ready register, breaking ties in favor of a change. By induction, all previous issues and their finishes were at least as early as in any alternative. At the alternative's next issue time there can be at most one previous job still outstanding. Thus one of the two registers must be available by then in the greedy execution too. The chronological release and final output drain are monotone, so this minimizes those completion times as well.
* For a prescribed issue sequence with gaps of at least one, if i is outstanding at the issue of j>i, then i+1 through j have to use the opposite register from i. This forces the switch after i and forbids changes through j−1. Incompatibility means three overlapping jobs. The constraints suffice because no two overlapping jobs can then share a register. At a boundary after i a change is forbidden precisely when an issue earlier than i is still outstanding at i+1.
* With a rank horizon H(q)≥q, intersect those constraints with interval availability. A nonempty admissible selection has to cover a maximum-rank site, so some allowed switch has H=f, the largest rank. Such a switch can always be added. Start there and run the backwards union algorithm, accumulating the maximum over *all* skipped sites, including forbidden changes. A forced change missed by this greatest solution is impossible. Handle the empty set separately. Binary search gives the least initial lead under a requirement to buy the **prefix of native ranks** through each required source.
* With the additional condition of a change at site zero, [dynamic programming](optimize.hpp) minimizes final drain for a fixed horizon. The state consists of the next issue time of the active register, the readiness of the other (raised to at least that time), the last retirement, the end of the open output work and the last switch's allowance. Reject a rank above that allowance. A change resets the allowance to H of the current site, after including that site in the previous interval. The wrap reaches site zero, with rank one, and is therefore legal. Componentwise earlier times and greater allowance dominate by monotonicity under either continuation. No frontier truncation.

[Small cases](small.cpp) check the algorithms against 8,190,000 selections including empty, singleton and odd cases in 12,000 problems. The optimal selection differs from the greatest in 11,000 of the 12,000 cases, possibly by ties. [Checks](small.txt).

## Drop the prefix restriction

With arbitrary delivery order, a fixed issue sequence admitting a forced first change has a simultaneous optimum at **every demand prefix**. Use the same direct acquisition rule as in the rotation test. Each required final line buys its own native line plus all the native lines in the additional stretches from its selected sites. The trigger rank at which a native edge first becomes necessary is the lesser of its own line's rank and the previous switch's rank, counting that switch strictly before it, with trigger one for the first edge. A source line inherits the minimum trigger over its edges.

Between consecutive forced switches the greatest possible previous-switch rank is the running maximum over allowed sites back to and including the latest forced switch. Take all strict record increases and all forced sites. This realizes those maxima simultaneously with no horizon assumption. Hence it postpones every individual source deadline as far as possible, minimizing every prefix count and the initial lead. [Implementation](admissible.hpp), [221,364 admissible small checks](point.cpp), [receipt](point.txt). The result applies to these prescribed issues. Equal final drain with a changed issue sequence, a different address construction or provisional lines is outside it.

## Exact-width model

[Prices](price.cpp) · [summary](results.txt) · [per block](price.csv) · [deadline optima](minima.txt) · [per block](bound.csv)

Use D’s original exact-width output rule, one store per full 32 bytes and per set bit of the residual. The later overlapping rule used by D for partial lines releases fewer stores. Keep these baselines separate. Time the free slots at the earliest possible issues. At equal wall time a slower schedule can have released no more output work and hence has at least those free slots. At its actual later ith issue the cumulative number of free slots cannot decrease. All these inequalities are also checked. Construct H as in the rotation study, with a budget for one forward line and using the earliest schedule. All comparisons count 431 blocks, medians over 233 large blocks.

| Plan | End ticks | Relative | Whole-line median lead | Median visit-only |
|---|---:|---:|---:|---:|
| Native | 1,027,441,245 | 1.805 | 895 | 895 |
| Square | 569,075,671 | 1.000 | 8,209 | 2,028 |
| Earliest G | 513,723,708 | .903 | 10,815 | 2,029 |
| H greatest | 639,098,589 | 1.123 | 2,029 | 2,028 |
| H optimum T | 595,806,651 | 1.047 | 2,029 | 2,029 |
| T with 8,192 more slots | 576,264,361 | 1.013 | 2,825 | 2,029 |

T retained 95,211,386 states summed across boundaries. Maximum width 12, 49,156,910 changes of register. This solves that fixed H problem. It does not charge the solution or grant an executing decoder the ability to predict load latency. Earliest issues require a median **57,231** initial slots under the full rank-prefix purchase. Under arbitrary source order their minimum is 10,815. The latter is 7,844 for the prescribed square issues. No large block reaches its own visit-only budget plus two under either of these prescribed issue schedules.

## Supplied execution

[Reader](reader.cpp) · [all trials](readers.csv) · [analysis](read.py) · [result](read.txt)

Reassign the addresses within the same lines with D’s binder. No block fallback. Check every selected and native spelling, both registers at return including lane exchange, exact output and guard, and each block CRC on warm-up. One thread on the shared Xeon VM. GCC 14.2 AVX2 BMI2, no PIE. CPU times for one copy accumulated over blocks, eight balanced permutations after warm-up. These are the **overlapping** output writers, with writable guard. Clock starts with answers, lane stream, addresses and output space supplied. CRC, input acquisition, scheduling, binding and checks are outside. S is the two-at-a-time square, Z runs the very same square through the variable reader with a supplied lane byte per visit.

| Arm | Median CPU ms | Median paired vs S | Second through seventh ratio |
|---|---:|---:|---:|
| S | 1,917.924 | 1 | 1–1 |
| Z | 1,948.324 | 1.0063 | .9971–1.0179 |
| G | 2,127.834 | 1.1177 | 1.0779–1.1302 |
| T | 2,130.315 | 1.1230 | 1.0883–1.1265 |

Even relative to Z, G costs 1.1011× and T 1.1034×. The reader has to act on the lane choice. The data distinguish the modeled price from acting on an irregular choice. They do not isolate branch cost, predict i9 time or exclude a physically regular issue mechanism. I would keep the fixed square as a control and investigate when the table itself needs to be real.

Run `bash research/synthesis/two_heads/replay.sh "$scratch" "$data" 1` with absolute paths, the [pinned inputs](../diagonal/replay.sh) and an available logical CPU. Reuses the [rotation inputs](../rotate/inputs.sh) and checks the deterministic results before producing fresh timings.
