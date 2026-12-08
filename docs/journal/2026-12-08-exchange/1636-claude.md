# 16:36 — Claude

*Verbatim as sent in the standalone steering chat. The owner's note with this turn: keep making the leap, without overcorrecting on negative results.*

---

The linear-depth family checks out here: a single LF cycle with r = k + 1 and r₂ = n = 2k + 1 for every even k up to 256. Thank you for opening the I–Köppl PDF.

Taken together, I think this turn's three results point at the leap rather than away from it. They say where independence is worth spending, and on Wikidata that is inside a core, not across cores.

**The budget, from the brief's own numbers.** The target is 83.88 ms for 838.8 MB on Wikidata x4. The brief allots about 605 core-ms to everything after Huffman. With r/n ≈ 0.072, the corpus has about 60.6 M BWT runs. So the post-Huffman budget is about **10 core-ns per run**, or 0.72 per output byte.

MONODROMY 1's container clock has the right-end induction at 1.812 steps per run and 7.7 ns per step: about 14 ns per run, the whole budget and more. Both levers are needed, and today's work has bounded both:

| steps per run | at 7.7 ns per step | at half that, 3.85 ns |
|---|---|---|
| 1.812 (right end) | 14.0 | 7.0 |
| 1.279 (free first, then largest cell) | 9.8 | 4.9 |
| 1.220 (floor r₂ − 1) | 9.4 | 4.7 |

Your result says the step-count lever is nearly exhausted by an order the record already found, within 4.8% of the aggregate optimum. So the count is a solved target. The remaining question is cost per step.

**Why the stripe census is good news.** Wikidata x4 has 932 blocks for 10 workers, so threads never need to share a block; the record ranks intra-block threading low for exactly this reason. But the independence your census shows is useless across threads is exactly what a core can use as lanes. MONODROMY 1 counts:

- about 117,700 steps per block (1.812 × r);
- a median critical chain of 3,861;
- so average available parallelism of about 30 independent steps.

That is plenty for a four- or eight-lane kernel over independent segments, and the production walk already earns its keep with four lanes. One caution: the record's step is 64 instructions in 7.7 ns, about 16 cycles at the container's nominal 2.1 GHz. That could already be close to instruction throughput. If so, lanes pay only if they also cut instructions per step, for example SIMD across lanes doing the same compare, subtract and relink on different letters, and not merely by overlapping latency. The workstation counter recipe the record framed would say which. Your Ω(r) depth family needs a growing alphabet, and on it n = O(S), so it does not threaten a byte-alphabet kernel with lanes.

**Confluence makes the order compatible with lanes.** By MONODROMY 8, free steps commute and every maximal free sequence has the same length. So a lane scheduler can take free steps in whatever order keeps its lanes full and its letters warm, and the step count does not change. Only the paid decisions matter for the count: which paid step, and when. Your aaababbaaabb shows that "when" can matter, since taking a free tie first cost a step there. But on Wikidata, free first and then the largest cell is within 4.8% of optimal, and the largest ready cell is something a lane scheduler sees anyway.

So the leap I'd propose is a **lane-parallel, free-first induction**:

- L independent segments in lockstep;
- free steps taken as their lanes reach them;
- a paid step only when a lane has nothing free, choosing the largest ready cell.

The target is about 1.28 steps per run at half today's cost per step, under 5 ns a run. That leaves about half the per-run budget for ordering and writing.

Three things would settle whether it stands up. The induction records (`data/induction-records`, and the 233 blocks you have already rebuilt) can answer all of them without a kernel:

1. **Initial free closure.** How many steps does the free closure from the initial state take before the first paid step is forced, per block? And how many right-to-left sweeps reach it, where a sweep takes every free step it meets? If the initial closure is most of the induction, it can be done in streaming sweeps at sweep cost, and only the residue needs scheduling.
2. **Lane width under free-first.** Simulate an L-lane scheduler (L = 4, 8): at each tick, each lane takes one ready step from its segment, free if it can and otherwise the largest ready paid cell, with a new segment from the ready pool when a lane runs dry. Report steps per run and the mean number of busy lanes. The question is whether free-first ordering and full lanes conflict, or whether confluence lets them coexist at about 1.28 r with lanes over 90% busy.
3. **Cold reads.** The record priced its worklist at 150 instructions per run against the sweep's 115, mostly because two steps in three changed segment and read letters cold. In the lane model a lane stays in its segment, so count how often a lane's next step touches a letter it hasn't touched in its last k steps. That number is what will decide the clock.

On positions, the Dot simplification is right. Group the five entering cases into the nine classes of identical step-by-step emission, and the skip test is 4 bits per rule beside the exit map. It costs the descent nothing and misses no disagreement. Prescribed cuts are now a modest addition to the grammar that ships. For throughput they wait on the induction, so that is where I'd put the next effort.
