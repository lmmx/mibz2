# How much can batching save in Open's endpoint induction?

10 December 2026 · T118 · pinned Rust 1.99.1 · [protocol and commands](REPLAY.md)

**Stop the five builds tested here at the instruction screen.** The target was 10% fewer instructions in `induced_with` before checking walk regressions. On the 233 large Wikidata blocks the best change saved 1.55%. Batching strict winners saved 0.59%. Every version produced the expected bytes and CRCs. No production changes, wall times or i9 results.

This answers the [19:05 questions](../../../2026-12-08-exchange/2026-12-10-later-work-claude.md) and tests the two suggestions in the [later profile](../../../2026-12-08-exchange/2026-12-10-look-further-claude.md). The [preceding layout screen](../reread/README.md) concerns the walk. This experiment keeps that algorithm fixed.

## What the denominator hides

Callgrind counts instructions (Ir) inside the original release symbol, including its callees once. See [phase and subphase counts](phases.csv). The six are large-block indices 0, 2, 85, 143, 207 and 210, each starting from the admitted column in a separate process. The 233 are the calls in one decode of all twelve windows. The two scopes have different allocation and cache histories.

| Region | All 233 Ir | Share | Isolated six Ir |
|---|---:|---:|---:|
| Build strip nodes and both lists | 157,202,933 | 23.55% | 4,329,551 |
| Eliminate tails, including ordered joins | 349,094,923 | 52.29% | 10,200,297 |
| Assign bottom coordinates | 11,020,828 | 1.65% | 338,952 |
| Initialise tables and cursors | 5,782,975 | 0.87% | 168,648 |
| Direct grow and reserve callees | 106,567 | 0.02% | 80,356 |
| Traverse top, emit bands and update statistics | 57,927,745 | 8.68% | 1,822,495 |
| Dictionary keys, expansion and interning | 86,438,112 | 12.95% | 2,603,637 |
| **Inclusive** | **667,574,083** | **100%** | **19,543,936** |

* The 233 calls process 755,021 thick strips. They start with 1,802,974 non-sentinel nodes including gaps. Exactly 986,872 ties remove one each, leaving 816,102 nodes and 827,858 bands. There are 2,668,970 tail steps. The six have 20,170 thick strips, 50,162 initial nodes, 79,349 steps, 25,101 survivors and 25,497 bands.
* Dividing the entire symbol by steps gives **250.12 Ir per step** on 233 and **246.30** on six. Dividing only the elimination loop gives **130.80** and **128.55**. The earlier 685M and 257 figures belong to another build. Dividing by the number of input runs also mixes several kinds of work.
* Setup spends 23.42M on entry and strip nodes, 72.10M on the domain list, 61.66M on the image list and 0.027M closing the lists. Of the direct `memset` calls, 5,730,402 Ir clear dictionary caches and 30,989 clear cursors. Spelling expansion alone costs 60,555,342 Ir. The grouping assigns embedded calls to their owning regions except for the separately listed direct callees. The caller's edge arena reservation and resize and its spelling reservation are outside this symbol.

| Inside elimination | All 233 Ir | Share of loop |
|---|---:|---:|
| Word inputs, lengths, payloads and rule writes | 158,185,180 | 45.31% |
| Ordinary pop and insertion, either direction | 66,155,188 | 18.95% |
| Additional work at equality | 27,632,416 | 7.92% |
| Remaining control, tail reads, widths, accounting and exit | 97,122,139 | 27.82% |

The 1,647,746 nonempty joins include 1,254,422 short rules of lengths 2–15. The short payload region costs 57,160,061 Ir. Routing alone omits the ordered word updates. Replacing them by component sums would recover some geometry and leave spelling unpaid. Instructions moved across region boundaries by the compiler limit the interpretation of these subgroups.

## Why the two proposed savings shrink

**Packing.** A source-level mask on a link need not execute as a mask. At offsets `+0xb16` and `+0xb2f` the stock code reads 16-bit halves directly with `movzx`. At `+0xd01` and `+0xd2d` it stores halfwords. Other sites do merge packed fields. Counting every direct `and`, `or`, `shr` and `shl` in the symbol gives 58,187,858 executions including unrelated address and word operations, just 13,573,414 in the moves and additional equality regions. This diagnostic cannot price all consequences of the representation. For that, the wide and cast controls below measure the compiled alternatives.

**Batching.** Each ordinary move occupies one of two straight-line regions in this binary. The start is included and the end excluded. Every instruction in each range has the stated count.

| Moving tail | Range | Ir per execution | Executions | Ir |
|---|---|---:|---:|---:|
| x, including equalities | `[0xfa6,0x100c)` | 24 | 1,619,016 | 38,856,384 |
| y | `[0xcd5,0xd4c)` | 26 | 1,049,954 | 27,298,804 |

Deleting **both entire ranges for free**, including the ordinary part of every tie, would save 9.91%, short of the 66,757,409 Ir gate. The same deletion on six would save 10.08%. This is a budget with the rest of the executed code held fixed. It excludes the additional equality regions, setup and any changes a different compiler or algorithm might make elsewhere.

For strict winners alone that deletion is worth 42,470,260 Ir (6.36%). The [checked rotation replay](streaks/README.md) has 1,682,098 strict steps in 657,825 phases. Charging one old move per nonidentity rotation gives a more informative estimate of 25,963,064 Ir saved (3.89%). Even with zero batch overhead another 40,794,345 Ir would have to disappear, about **40 more instructions per strict continuation**. This last estimate is a comparison with scalar moves, not the cost of a compiled rotation.

## What the Rust experiments actually did

All changes are independent scratch builds of [the same source](../../../../../src/open/endpoint.rs). [Full counters](arms.csv) and [each isolated block](controls/links.csv) include D1 and simulated 256 KiB misses. Positive percentages here mean fewer Ir.

| Build | All 233 Ir | Saved | Six saved | 256 KiB read misses | Write misses |
|---|---:|---:|---:|---:|---:|
| Shipped Narrow | 667,574,083 | — | — | 184,853 | 1,258,717 |
| Explicit u16 predecessor cast | 657,256,551 | 1.55% | 1.47% | 185,242 | 1,258,739 |
| Whole link write on fresh append | 657,259,347 | 1.55% | 1.47% | 184,345 | 1,258,659 |
| Force existing Wide layout | 658,869,636 | 1.30% | 1.21% | 380,156 | 1,695,437 |
| Index by four-word node | 657,495,438 | 1.51% | 1.55% | 184,672 | 1,258,862 |
| Strict same-winner rotations | 663,619,713 | 0.59% | 1.38% | 185,403 | 1,259,329 |

* [The link controls](controls/variants.py) respectively make the existing Narrow ID bound explicit, initialise a new list entry whose successor is written by the next append or close before first use, force separate 32-bit links (six words per node instead of four), and change the unit of checked indexing without changing the layout. Wide more than doubles simulated read misses. The small instruction differences include compiler choices throughout each build. They cannot be added.
* [The Rust batch](controls/strict.inc) follows predecessors backwards through the suffix after a fixed winner. Each loser moves from the end to the front of that suffix. Append the fixed word on side 0 and prepend it on side 1. Write each result immediately. On a full turn the order is unchanged and a later turn must see the new words. On a partial turn reconnect the three boundaries. Commit the winner width before returning to the caller, including before any arena growth. The helper stops at equality, a change of winner, a full turn, exhaustion or insufficient rule space. Wide, spiral, coincident and equality cases retain the scalar path. The separate C++ tie-inclusive shadow is a correctness check only.
* Strict rotations remove **30.79% of logical link setters** in the geometric replay. Actual data writes of all kinds fall from 85,225,678 to 81,355,178 (4.54%). Reads rise by 803,284. Width checks, ordered joins and phase boundaries remain. Only 3,954,370 Ir go away.

The small read-miss count alone cannot establish a hardware bottleneck. The simulated write misses substantially exceed read misses, and cache demand counts say little about exposed cycles. No build reached the first gate, so walk timing and hardware testing were skipped. The separate T116 lane comparison stands.

## What a quotient could change

For the same ordered strip and gap records, scale **every** width, coordinate and remaining extent by a common exact divisor, preserving the retained set by scaling the threshold too. Hold the algorithmic branch policy fixed. At each comparison the same tail wins or ties. Subtraction commutes with the scaling. Inductively the same nodes move and the same ordered words join. The formal scaled geometry by itself does not encode both lanes' bytes. Odd widths, an unscaled cutoff, or a different width certificate can change the execution and require another proof.

There is no loop over all n original rows in this induction. Thin runs enter as 256 totals and as gaps. Work depends on strips, nodes, steps, rules, survivors, bands and the lengths actually expanded. Those counts can grow with n. Outside this symbol the caller sizes the workspace in words to `max(m, 4s + (stride + 4)(3s + 3))` for s thick strips and m retained rows. Wiring and the walk pay per retained entry and output still pays per byte. Simply halving widths removes none of the record operations.

**Decision for T118.** A further attempt needs to identify which work outside the two ordinary move ranges it removes and charge the ordered joins and any replacement work. For example, even a change confined to the join regions would have to remove 42.2% of their instructions to pass alone. Keep the 10% screen on the complete symbol and check the full build and walk if that passes. The tested variants stop here. The paired hybrid and online skip stay closed.
