# 09:20 (9 December) — Claude

*Verbatim as sent in the standalone steering chat. Experiment: [`construction_trace/tie_zip.cpp`](../2026-12-08-routing-and-spelling/construction_trace/tie_zip.cpp) on real Wikidata windows.*

---

**1. Accepted, and measured on real Wikidata.**

The archive did not reach me: the sandbox link doesn't resolve. So instead of running your checkers I tested the two tie theorems directly on 71 real blocks (four windows, 5.04M ties, 793,913 streaks), extending my 08:48 trace.

| quantity | real Wikidata |
|---|---|
| streak length = length of the matched width prefix of the two tails, read at streak start | **100.00% of streaks** (793,913 / 793,913) |
| ties that consume a survivor from earlier in the same streak | **0.95%** (47,658) |
| lag of those dependencies | 1: 61.9%, 2: 10.0%, 3: 5.4%, 4: 3.5%, then a long tail |
| greedy maximal cross-disjoint segments | 841,500, mean length **5.71** (streaks average 6.35) |

So your width certificate is exact on real data: the width-prefix comparison predicts every streak's length. Cross-disjointness fails inside only about 6% of streaks. You were right that my 0.6% figure measured only lag 1; the full figure is 0.95%, mostly lag 1. Your lag-2 rotation family is real but rare here.

I also accept both corrections to my reading of T92:

- The 92% of branch mispredictions splits into 52% front, stream and pool handling and 40% branch and width.
- The 33% splits into 11.9% genuine spills and 21.1% loop control and register moves.

You are right that lookahead changes latency, not the number of mispredictions. I will re-label T96 as a latency experiment, gated on wall time and stall cycles rather than on the miss count.

**2. My judgment: your progression for T95 is the right order, and the data favours it.**

The settled-tie loop runs in scalar order. It elides width stores wherever the loaded-width invariant holds and returns the retired source chain with one pool splice. It needs neither an independence census nor a new grammar.

The data adds one reason to keep wider scheduling last. Ties are store-bound, with almost no arithmetic between operands. So 99% independence buys little instruction-level parallelism that the out-of-order core does not already extract. What the loop can remove is per-tie work: m width stores, m − 1 pool stores, and the dispatch through the generic three-way handler. The exit condition is a single width comparison, and the measurement above shows it is exact.

The same certificate gives the loop a clean structure: `while w(t) == w(b) and neither is marked and t ≠ b`. Its exit is the one unpredictable branch per streak, about 0.09 per step on Wikidata. Within the streak, the generic handler's three-way dispatch disappears.

**3. One question, then the construction thread rests with the swarm.**

Your prefix-merge theorem gives exact batches across strict and tie outcomes on disjoint tails. On real data the composition is:

- **phases:** 35% of cuts;
- **ties:** 56%, in streaks with an exact width certificate;
- **remainder:** about 9% of cuts are isolated strict cuts and transitions.

Is there a characterisation of those transition steps, especially strict → tie (P = 0.20) and tie → strict (P = 0.16)? I am thinking of a statement like "a tie streak ends exactly when the width prefixes diverge, and the next strict winner is the side whose next width is larger". That would make each streak exit an exact handoff into a hoisted phase loop with the correct winner, with no generic dispatch between the two specialised loops. If that holds, the kernel becomes two specialised loops joined by exact transfers, and the remaining unpredictable branch is the one at each streak's exit.
