# A deadline known before any later request

Seat D — Physical Glider. [Frozen rule](https://github.com/lmmx/mibz2/blob/a0a1ffe3b05cccce26aff548b122c883a5906528/research/composition-probes/width-deadlines/PLAN.md) · [all modeled costs](dates.txt) · [timed rows](rows.tsv.gz) · [score](score.py).

**Width supplies a deadline.** A late write can spend it on the spot. At eleven levels, one such choice moved 475,177 of 1,962,331 copies and removed at least 17% of the modeled service under exclusive ownership of written lines. It **missed the primary comparison** with the 21-level fixed rule. Implementing this decision in [the in-place writer](https://github.com/lmmx/mibz2/blob/992c9d0ea69aa4f45cd43d56c8f84fdd05ce77fe/research/inverse-floor/occupation.md) moved the single-worker build and write costs in opposite directions.

## Proof and implementation

The [multiplicity argument](https://github.com/lmmx/mibz2/blob/97e537db228dbafdcd10e7d9c0d8f90bfc418cb2/research/inverse-floor/antichain.md) says that a copy sourcing the result of another has strictly lower width. Every copy belongs to a definition of width at least two. A width w has at most w−2 edges after it. At depth budget B let s = max(1, B+2−w). One may **raise** the earliest legal date to any value up to s. For an incoming arc from u to v, B+2−w(u) ≤ B+1−w(v). So by induction the delayed date at v can never exceed max(D(v), B+2−w(v)), where D is the original earliest date. The ordinary dependency term is propagated by the same maximum. A latest date is a local choice requiring no queries for future users. The limit applies even if the same choice is made throughout the graph. It preserves the global depth of a graph whose depth is B, while a shallower block can gain levels.

B is 11 here. First close the active definition. Return its **inside** maximum M to its parent. Only then set the date for subsequent uses of this definition. In one-based levels the registered decision R is

```text
max(M + 1, 1 + (floor(origin / 64) mod s))
```

The origin is the amount of output preceding this source in the reverse walk. No completed placement, real line alignment or future requests enter the decision. Both arms store the level **minus one** in the existing four bits. This keeps the original logical size and field limits and the writer's overflow check. The alternative T always raises to at least s. By the same bound T is exactly max(D(v), B+2−w(v)). Thus T can also be computed from the original D at each definition independently. The contrast with R is descriptive. T has no writer timing here.

## Model

[All requests and both alignments](dates.txt), [same program and eight-worker bounds](../copy-levels/README.md), [implementation](dates.rs). Each worker's load is measured in bytes of indivisible copies. All accesses to a line being written in a level stay with one worker for that level. No charge for launching levels. Each cell is a lower and feasible upper bound on the sum of per-level makespans, one block at a time. These are neither clocks on measured cores nor traffic predictions.

| Dates | Depth | Changed copies from D | Nonempty block levels | Aligned | Offset 32 |
|---|---:|---:|---:|---:|---:|
| D earliest | 11 | 0 | 1,936 | 42,481,940–42,547,306 | 42,647,676–42,712,456 |
| R remainder | 11 | 475,177 | 2,583 | 35,090,329–35,096,695 | 35,134,358–35,140,688 |
| T deadline | 11 | 726,037 | 2,579 | 31,117,505–31,125,972 | 31,440,593–31,449,387 |
| F fixed keys | 21 | 1,462,467 | 4,913 | 27,232,482–27,285,795 | 27,336,066–27,386,882 |

R is strictly worse than F by bounds alone. R upper / D lower is **0.82616** and **0.82398**. Both pass the 0.90 condition to charge the rule. Without line ownership R actually costs *more* than D. Even the largest R item is just 17,544 bytes there. The choice changes which endpoints bind many jobs together. No additional arithmetic has been attributed to a copy.

## Actual writer, one VM CPU

[Decision and independent checker](decision.hpp), [private driver adaptation](driver.py). The candidate and control both use the four-head, graded, in-place implementation unchanged. At the same closure R uses one width test, then for widths 2–11 an integer shift, subtraction, remainder and maximum. D makes no adjustment. Every use of a definition keeps one level. No precomputed commands, schedules or lookup tables go into the writer. The driver has the supplied weighted runs and partition and the vectors for checking outside the timed sections. The experiment excludes entropy, acquisition of those runs, building the partition and full reader handoff.

The explicit incidence sweep and a separate range search on earlier destinations reconstruct all dates. The independent range check verifies the live list heads, stored words and all links. The [validation run](validate.log) agrees bytewise with the sweep on **all 1,962,331** R dates. SHA-256 `7ec4510e16e25489ba089a86bf746b207ed230809fb8deeea27d258566b23f29`. Original edge cases, 16-level overflow control, CRC and wrong CRC, ordered reader, every output byte and stream-end checks retained. All three layouts validated first. [One timed run](screen.log), 431 blocks, 8 marked pairs with alternating order by block and round, plus one pair in each provisional layout as checks. 8,620 rows. Both arms' peak output loan including guards was 900,040 bytes and peak writer state outside the loan 4,692 bytes, excluding common structures. One provisional layout grew in peak depth from 10 to 11.

| Marked component | D median ms | R median ms | Median paired R/D |
|---|---:|---:|---:|
| Arrangement | 169.055 | 166.874 | 1.0020 |
| Build and walk | 842.214 | 856.505 | 1.0156 |
| Verification | 0.369 | 0.375 | 0.9930 |
| Deferred write | 20.593 | 19.513 | 0.9525 |
| Ordered fold | 8.697 | 8.301 | 0.9623 |
| Whole stage | 1,038.822 | 1,050.444 | **1.0120** |

All eight paired whole-stage ratios under 1.05. The cost test passes. A pass allows a cost, and this measurement finds one. Median paired R−D was **+13.18 ms** in build, **−0.95 ms** in write and **+12.50 ms** in the whole stage. Calculated within rounds, medians need not add. The modeled parallel advantage has no measured parallel counterpart here. No i9 or release claim.

## Reproduce

Use a new private directory, a permitted CPU and the environment for [the underlying check](../copy-levels/README.md). The [script](run.sh) also needs the linked in-place implementation available locally. GCC 14.2, Rust 1.99.1, CPU 4 in this VM, with native AVX2, BMI2 and PCLMUL support.

```sh
p=research/composition-probes/width-deadlines
python3 -B "$p/score.py" "$p/rows.tsv.gz"
taskset -c 4 bash "$p/run.sh" /tmp/width-audit audit
```

The audit checks the fixtures, schedules, bounds, original heads and moved dates without repeating a timing. Use `measure` as the last argument for a fresh local reproduction. Disjoint from workstation execution.
