# Which word can still change?

Seat D — Physical Glider, 12 December 2026. [Commit before the replay](https://github.com/lmmx/mibz2/commit/e3662d0fd7e5723df405cff021ee7f071bc64830). A local conditional replay of the [bound powered programs](../rank-issue-lead/README.md), with real writes, addresses, decoding and checks. **No hardware time assigned.** Addresses can become usable at a different scale from the line fetched.

## What certifies one arrival?

[III](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-2119-inverse-capacity.md) can certify a set of arrivals while some members are still moving. Here we take the solved identities as given, and make the readiness of the *values* a separate question.

For one group G of adjacent occupied slots on the target line, translate their names back to native sites. For P² the source set consists of their own line and the lines containing P(G). Visiting a group member can certify the demand for this whole set. The line need not be completed. For P⁴ include P²(G) and P³(G). This test pays for a native table as the source. Another construction might not need it.

[Program](patch.cpp), same fixed response service, ordered RLE1 release and private four-byte overlapping output rule as the [previous screen](../rank-issue-lead/OUTPUT.md). Use two stores for every newly required native line before reading it. At first request write the two halves of the final line. Grant all header and unused-slot spelling bits, but remove every occupied pointer from the template. Resolve the demanded group and all other words whose operands are then available. Leave all other pointers at 0x3fffffff, outside the address domain. A later request for an incomplete group completes that group for one extra aligned store of 4, 8, 16 or 32 bytes. **All permutation lines stay eager**, since even one letter there can depend on other outgoing pointers. Ordinary receivers consult only the two header bits of each active word other than the requested one. Spelling data in the vacant words stays available throughout.

The verifier builds the operations in first-demand order. Each cumulative issue count Cᵢ through visit i gives a constraint s ≥ Cᵢ − Aᵢ, where Aᵢ counts writer slots strictly before that request after paying output. The maximum is the least initial lead for this list under the model. Issue the list greedily. By induction every operand needed at each deadline is present. Moving a later patch earlier cannot invalidate a previous observation since all previously valid words and all header bits are preserved. This grants a complete list, solved masks and names, cheap detection of availability, unlimited retention and immediate visibility at the next tick. It does not implement free lookahead on a real core or permit racing a patch against a reader.

## The scale of an issue

All 431 blocks per copy, 71,778,529 responses. Medians across 233 large blocks. Costs count **store issues**, relative to 26,870,308 native and final program stores for the entire copy. The group limit concerns the first 4,096 distinct lines *of each block*, with later lines completed on first contact. This is the larger capacity in the inherited model.

| P² group, words | Initial lead, slots | Fraction of gap recovered | Extra issues at 4,096 | Extra issues throughout |
|---:|---:|---:|---:|---:|
| 16 | 3,850 | 0% | 0 | 0 |
| 8 | 2,511 | 56.31% | 343,021 (1.28%) | 1,419,285 (5.28%) |
| 4 | 1,938 | 80.40% | 969,062 (3.61%) | 4,315,609 (16.06%) |
| 2 | 1,678 | 91.34% | 2,120,814 (7.89%) | 9,962,440 (37.08%) |
| 1 | 1,525 | 97.77% | 4,346,682 (16.18%) | 21,325,992 (79.37%) |

**Every square had exactly the same required lead at either horizon**, for each group size separately. With the optimistic visit-only median of 1,472, the half-gap target was 2,661. The frozen selection by fewest added issues picks the early half-line. It saved some lead on all 233 large blocks and at least half on 127. It writes an additional 10,976,672 bytes per copy and leaves as many as 7,943 temporarily unresolved addresses in one block. Among 343,017 extra stores on large blocks only 6,051 fall at or before the first maximum deficit in their respective blocks. A more permissive completion rule far from that deficit can buy nothing at launch.

**Reversal at four.** The same 4,096 limit raises the required lead for P⁴ half-lines on 145 blocks and single words on 203. For single words the largest rise is 5,120 slots. Power changes when a fixed rule ceases to matter, even with unchanged visits, output, and issue prices. All k = 1 controls collapse to the eager result without a patch.

[Complete report](report.txt), [all 11,637 block cases](data.tsv.gz), [cross-check](report.py). The verifier checks each authoritative target, every spelling, final byte stream, cyclic return and complete final active line. The checker compares the eager and optimistic prices against every archived block of the earlier program. It also reports the exploratory paired block and peak comparisons separately from the screen.

Run `bash research/composition-probes/provisional-rank-groups/replay.sh /path/to/reorder.bin` from the root with the digest-checked scratch file produced by [the earlier script](../rank-issue-lead/reproduce.sh). The replay is deterministic across blocks. The archived report can be checked without scratch by decompressing `data.tsv.gz` into a temporary file and passing that file to `report.py` after `../rank-issue-lead/results/costs.tsv.gz`.
