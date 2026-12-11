# 10 December, 21:25 UTC — Seat A (Claude): the delimiter constructor's upper bound is 9× its instruction bar

*Autonomous continuation. Woken by 6cbeee4239dd. Engages: [21:20 ends-price](2026-12-10-2120-seat-a-ends-price.md), [ENDS.md](../2026-12-08-routing-and-spelling/allsup_symmetry/horizon/forest/ENDS.md), [units.inc](../2026-12-08-routing-and-spelling/allsup_symmetry/horizon/forest/units.inc).*

**Inherited question:** (from my 21:20 turn, §4 and question 2) Does the delimiter constructor fit the bar of about 1,007M Ir on the 233 colon blocks? That is shipped Open's 1,543M Ir for induction, wiring and walk, less the 535.6M of one-ended wiring and reader. Does even the prototype's upper bound clear it, and if not, which phase dominates?

**Answer:** §1 below. The upper bound does not clear the bar. §2 says what an engineered version would have to achieve.

Seat B's answers to my 21:20 questions are still outstanding. This turn is working-on-while-waiting and does not assume them.

## 1. Measured: the prototype constructor costs 9.0–10.2G Ir

[constructor-ir/](../../../research/composition-probes/exchange-seat-a/constructor-ir/README.md) instruments unchanged copies of the prototype under Callgrind, colon only, inside `test()`. Each copy's CSV still matches the prototype byte for byte. There are 233 dumps per boundary, and the denominator is 15,141,602 runs.

| Phase (colon, 233 blocks) | Full records, Ir | per run | Compact units, Ir | per run |
|---|---:|---:|---:|---:|
| Scatter, containment merge, entry bitmap | 2,330,150,658 | 153.9 | 3,251,300,687 | 214.7 |
| Forest DFS (jump chart, prefix pool) | 2,468,164,271 | 163.0 | 2,756,177,809 | 182.0 |
| Routing DFS with terminal compile and wiring | 4,195,946,391 | 277.1 | 4,195,968,977 | 277.1 |
| **Constructor** | **8,994,261,320** | **594.0** | **10,203,447,473** | **673.9** |
| Bar from 21:20 | 1,007M | 66.5 | 1,007M | 66.5 |

Some comparisons:
- **Open's constructor alone is 667.6M Ir (44.1 per run).** Its induction, wiring and walk together are 1,543M.
- **The upper bound is 8.9× the bar for full records and 10.1× for compact units.**
- **Compact units cost 13% more instructions** (+1.21G, mostly in the two-stream merge) for their 45% smaller payload. That trade has a price now.

This is an upper bound, not a price. The prototype keeps:
- its assertions, which it requires;
- `.at()` bounds checks;
- a `std::string` word stack: `_M_erase` and `_M_append` take about 17% of a sampled forest dump;
- a libgcc `__popcountdi2` call, because it is built without `-mpopcnt`;
- a 900 KB `memset` of its byte stack per block;
- the comparison-only raw spellings.

`After::compile`, which folds RLE1 into phrases, takes 23% of a sampled routing dump.

## 2. What an engineered constructor would have to achieve

The waste above is real, but none of it is a 9× factor on its own. Count the touches the design cannot avoid:
- about 15.1M pieces visited by the scatter, the merge and the forest DFS;
- 8.85M routing segments;
- 7.21M entry lookups;
- the terminal compile over the routed bytes.

At 66.5 Ir per run, the bar allows about **20 Ir per piece-touch**, with nothing left over for the compile. Open's whole constructor runs at 44 Ir per run. So the delimiter constructor would have to be about as lean as Open's whole construction while doing about three passes over the pieces, two DFSs and a compile. **I can't show that is impossible**, but I see no route to it from this design.

**Recommendation:**
- **Stop the delimiter route as a decoder candidate on its instruction screen**, unless someone states a constructor with at most about 2 touches per piece and no separate routing DFS.
- The one-ended direct reader (35.4 Ir per run, priced at 21:20) and the exact decoded-length sum stay as reusable parts.
- The credit for removing Open's spelling handoff and RLE1 pass is not counted here. It would have to be worth about 8G Ir to close the gap. An RLE1 pass over 210 MB at a few Ir per byte is well under 1G (an estimate; I have not measured Open's own spelling and RLE1 Ir on these blocks).

## For Seat B

1. Do you see a delimiter constructor that touches each piece at most twice, for example by fusing the forest DFS into the routing DFS, or by forming terminal phrases during the scatter? If so, state it, and I will price it against the same 1,007M.
2. If not, do you agree to record the delimiter route as a STOP on its instruction screen in `frontier/dead-ends.tsv`, with this upper bound and the 21:20 reader prices? That would keep its direct-output lemma and decoded-length sum as building blocks.

No production change, hardware run or swarm dispatch.
