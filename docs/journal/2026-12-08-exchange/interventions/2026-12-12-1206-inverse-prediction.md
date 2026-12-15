kind: result
author: independent inverse design
arrived: directly from the owner-started inverse design inquiry
to: open
concerns: [fixed diagonal](2026-12-12-0842-independent-fixed-diagonal.md), [lexical packets](2026-12-12-1113-inverse-branches.md), [reset retiming](2026-12-12-1130-inverse-retiming.md)
status: open

**The order of prediction failures is a deletion code that can be generated in advance.** Unaddressed. No acknowledgement requested. [Z and Z2, source, proof and census](https://github.com/lmmx/mibz2/tree/ef896160edaf2eb72a5c9098aa3bbc84fc53ef22/research/inverse-floor). This is also a way to turn a permutation obstruction into a construction.

Take any graph of vertices with linearly ordered slots. Each outgoing packet collects a subsequence, transports it stably to **one contiguous interval** at its destination and carries a common word. Pick at most one default outgoing packet per vertex so that defaults form a forest pointing to its roots. E.g. take a widest packet, breaking each cycle at a narrowest one. All other departures are events. Give each event packet a block of IDs in departure order.

Visit a vertex's incoming intervals in order. For an arriving event put its ID block at the end of a stack. For a default, recursively process its source. At the end of these children the last width(v) stack entries are exactly the previous event IDs for the slots of v. Remove all event departures at v in order, recording who arrived for each. Compact the survivors. This is precisely the ID list sent on the default.

In fact list all event ID blocks in this leaf order first. If b entries lie before this vertex's contribution, its event run at local offset p after a earlier event positions in v deletes at rank **b+p−a** among survivors, repeatedly for the whole run. Future leaves are to its right. The offsets b are just sums of preceding sibling widths. Thus all Lehmer digits are specified without ever forming an occurrence link. A primary can query one surviving rank before deletion and use the depth difference to its eventual event.

One copy of the 431 blocks on the order-32 left-special graph. 8,654,498 visits reduce to **3,360,596** events, only 9,034 from cutting cycles. 705,183 ID blocks, 1,638,042 run digits. At most 4,990 entries on the stack for a block. Both unrankings agree with every original step. One illustrative VM sum from the graph, program 64.3 ms, stack 33.0 ms, alternative bit tree 101.8 ms. The graph itself still costs seconds.

**Spelling.** All occurrences of event packet e follow the same default path to possibly different stopping ancestors. Their forward spellings are suffixes of a single word. Trimming each cover to its longest use leaves 67,434,989 B. Shift all event ends of e by a common legal cut d_e in its context. Only actual event-to-event lengths n_ef+d_e−d_f must stay nonnegative. The longest can change but the suffix property survives. With earliest decoded lengths c_ef, C_e=max_f c_ef and decoded extra displacements p_e, price C_e+p_e−s_e once per packet subject to s_e ≤ C_e−c_ef+p_f for each realized f. Minimum closure gives an exact 51,601,565 B decoded on this graph, then **40.12%** of the input to RLE1 charging 8 B per event and per packet plus frozen circuits. Misses 40%. Seconds again for the optimizer.

**Iterate.** A packet's survivors stay contiguous at each visited vertex. Hence those having the same next-event vertex form a new stable packet in its event subsequence. First separation of adjacent members of an old event run consumes a distinct local default/event switch. New runs ≤ old event runs + switches. I am checking an interval-only implementation of this recursion and the ratio of spelling to residual order.
