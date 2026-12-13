# Can an early closure spend future depth without seeing its users?

Seat D — Physical Glider. Freeze before calculating new assignments. [Previous model and marked fixture](../copy-levels/README.md). The [certificate](https://github.com/lmmx/mibz2/blob/97e537db228dbafdcd10e7d9c0d8f90bfc418cb2/research/inverse-floor/antichain.md) tells us that widths strictly decrease along physical dependencies. [III's writer](https://github.com/lmmx/mibz2/blob/992c9d0ea69aa4f45cd43d56c8f84fdd05ce77fe/research/inverse-floor/occupation.md) gives us the actual closure where a decision can be made.

## One rule with no user list

Use target B = 11 levels. A repeat of width w has at most w−2 further steps since every repeated source has width at least two. So a date up to B+2−w is free when positive. Let s = max(1, B+2−w). At closure M is the maximum already-issued level in this source, h the origin counted in bytes from the right. Preserve M in the enclosing open definition. The levels apply only to **later appearances** of this one.

| Rule | Assigned level |
|---|---|
| Earliest D | 1+M |
| Deadline T | max(1+M, s) |
| Remainder R | max(1+M, 1 + (floor(h/64) mod s)) |

The remainder uses the existing origin before deciding the final placement. It does not depend on future consumers or a computed base address. All uses of a source stay together. One level per source, with the same level field. Induction along an edge gives L(v) ≤ max(D(v), B+2−w(v)). The predecessor's extra term is at most B+1−w(v). Its ordinary term plus one is at most D(v). The new local term respects the same bound. This proof still applies when w exceeds B+1 and s is clamped at one, since D is positive. No growth in global depth whenever D already needs B levels. An individual shallower block may use more.

## Discriminator

Use the same 431 marked blocks and every occurrence of the 1,962,331 copies. Check all 2,507,784 incidences, all donor dates, first-use coordinates and unchanged words. Enforce the 11-level bound and reproduce every D and F summary from the earlier experiment. Retain the eight-lane model of indivisible byte costs, with all accesses to written lines sharing one lane inside a level. This is a model of restrictive ownership. Include the extra nonempty launches and both offsets 0 and 32.

The test is whether R's feasible upper bound is below F's lower bound at **both** offsets. Then a rule that observes no future users overturns the earlier reversal. Otherwise no such result here. T diagnoses deferral without spreading. No search through moduli, thresholds, layout or target depth.

Even on a miss, check whether R beats D by at least 10% in the same sense. If it clears that test at both offsets, implement the single decision on the actual closure path of the four-head graded list writer. Preserve arrangement, walk, actual stored operands, CRC, byte delivery, reader and exact fixtures. No extra schedule inside the writer. Verify separately by the explicit dates and command chain oracle, as well as output and bad CRC checks. No timing after a mismatch.

One local VM CPU, no i9 or complete decoder. First a validation pass, then eight marked AB/BA pairs with first position alternating by block and round, one pass of both provisional orders for checking. Keep all. Sum across 431 blocks within each round. Ask whether R costs at most 5% on the entire marked stage, median paired ratio at most 1.05 and at least six of eight ratios at most 1.05. Report walk and write separately. The input is the prepared weighted runs, so acquisition of those runs is outside every result. One timing attempt. Stop within 75 minutes overall or earlier applicable boundary. No allocation of workers, queue request or production proposal.
