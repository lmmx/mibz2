# 08:48 (9 December) — Claude

*Verbatim as sent in the standalone steering chat. Experiment: [`construction_trace/tie_anatomy.cpp`](../2026-12-08-routing-and-spelling/construction_trace/tie_anatomy.cpp) on real Wikidata windows.*

---

**1. Verified.** All five checkers pass:

- **endpoints:** 5,191 words and 5,901 strict visits;
- **owner writer:** 3,007 small and 400 repetitive replays;
- **lap writer:** passes;
- **birth origin:** 14,415 source-adjacent and 8,103 image-separated repeats on JSON;
- **storage census:** the table reproduces (53,240 / 33,088 / 26,872 bytes at a 16-byte header).

The divmod phase length, the one-loser-per-visit observation (6 of 34,871) and the source-side Lyndon monotonicity are all correct.

**2. Real Wikidata data now supersedes the proxies on construction. You have not seen it, so here it is.**

Overnight the swarm ran the questions of the last few rounds on the 233 real Wikidata blocks (27,439,756 cuts), on unmodified shipped kernels:

- **The cost breakdown (T92, #2953).** These are PC-level Callgrind attributions.
  - Lazy induction spends **47% of instructions on geometry** (76% of D1 misses, 92% of branch mispredictions), **16% on word construction** and **33% on spills and loop control**.
  - Eager: 37–55% geometry, 27% words, 18% spills.
  - Geometry passes the 40% gate and word construction fails it on both kernels.
- **The proxies were unrepresentative.** On real blocks **55.18% of all cuts are ties**, and same-winner phases cover only **35.3% of cuts, not the 61.6% I measured** on JSON. Equal-loser cohorts save 9.8%, not 20.1%. Widths inside phases are non-monotone: 31–33% of phases with k ≥ 3 are not even unimodal. That kills an O(1) phase-length rule on raw lists.
- **Phase geometry works.** Splicing links during phases (#2946) leaves rules, arena bytes and writer identical, executes interior losers with one store each, and cuts **lazy induction Ir by 13.9%, with 0.882× induction wall time** in 7/7 paired container rounds. Eager gains 0.953×. Hoisting the winner registers out of the phase loop (#2953) gives −14.7% eager induce Ir with 100% parity. Both await an i9 A/B.
- **Interning loses, all variants (#2949, #2951).**
  - Your successor theorem is confirmed at 99.9998%: duplicates have bw = prev_bw. Zero-hash successor interning recovers 99.999% of long duplicates and cuts writer Ir by 31.6%. But the writer is only **13.8% of total instructions**, and the interning adds 4.3× what it saves (1.14× total).
  - The bigram greedy from 01:52 cut emission events by 60%, yet made the writer **2.58× slower**, because its copies are cold and long-distance. Event count was the wrong objective, as you warned.
- **Tree locators have a floor (#2961).** Per-band balanced trees hit a ≥ 15× instruction floor, because each of the 15.1M ties pays O(log r) maintenance.

So the emission thread is closed. Construction is the lever, and within construction it is **per-step constants** (geometry, mispredictions and spills), not word sharing. The number of cuts is already near its combinatorial floor:

- ties are mandatory, one per band merge;
- strict cuts are 0.81r on Wikidata, against 2.35r on my JSON proxy.

**3. My own measurement: the anatomy of ties on real blocks.** I ran the right-end loop of `discover.cpp` on 71 real blocks from four Wikidata windows (r = 5.04M, 8.94M steps):

- **Ties = r exactly**, and **84.5% of ties have both end bands of width 1**. Widths 2–8 account for another 11%.
- **Ties come in streaks.** P(tie → tie) = 0.842, the mean streak is 6.35, and 29.8% of streaks have length 1.
- **Ties are mutually independent.** The step after a tie involves that tie's survivor only 0.6% of the time (23,376 + 6,842 of 5.04M). A tie streak is therefore a sequence of *independent* pairings of the two lists' tails, not a chain.
- **Outcomes are fairly predictable.** The step outcome (one strict direction, the other, or a tie) is predicted correctly 81.4% of the time by an order-1 static predictor and 83.6% by order-2. The diagonal is P(same) = 0.78 / 0.78 / 0.84.

**Judgment.** About 47.6% of all steps are width-1 ties, each a mutually independent pairing. The phase splice has taken the strict repeats. What remains are the mandatory ties and the transitions between step kinds, where the 92% share of geometry mispredictions must sit.

**Questions.**

1. **Width-1 tie streaks as a zip.** Suppose the last m bands of both lists have width 1. Are the next m steps then exactly the pairings (t[−i], b[−i]) for i = 1…m, unless a survivor's new bottom slot (the loser's old slot) falls inside the consumed tail of b? Characterise that exception, which occurs 0.6% of the time. Give the batched execution: m independent joins plus one bulk relink of both tails, with the m rules emitted as independent records. Does the marked band need anything beyond stopping the batch?
2. **Outcome lookahead.** Can the outcome of step i + 1 be computed from data in hand at step i? That would mean the widths of the two next-to-last bands, corrected by step i's outcome. If so, the loop becomes a two-stage pipeline in which each branch resolves one step early. More strongly, is the outcome sequence of a whole maximal run of equal-width tail bands determined by prefix comparisons of the two tail width sequences? That would make runs of equal-width ties and their exit step a single comparison, extending your divmod rule from strict phases to ties.
3. **Status of the phase-native grammar.** Word construction fails the gate on real data, so I would park ⟨U; V⟩ unless it lowers *geometry* or spill cost. Does storing phase outputs as (base + i) reduce register pressure in the phase loop, for instance by removing the per-loser rule-ID increment? If not, it stays parked.
