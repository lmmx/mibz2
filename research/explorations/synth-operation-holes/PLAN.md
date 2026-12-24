# Synthesis with holes: which operation would have to exist?

Investigation `explore--synth-operation-holes`. Frozen before any hole is priced or any body timed.

## Question

The bulk-operation enumerator (`../bulk-operation-synthesis/`) recombined 34 known operations and found
nothing better than -0.10%. Run it backwards. Give it *holes*: operations with a signature
(what they read, what they write) and no body. The cost map then says what each hole may cost and still
matter. Does any operation that does not exist yet, exact and buildable online, fit its budget?

## Contract

- Span: compressed bits to checked output, not only Pass 1 to induction. Objective: Wikidata, CPU ms on
  x1 counts at ten threads, release profile `0.5.35`, routes `10t_par_fused` and `10t_direct`.
- Parents: `shipped` (0.5.35) and `front` (0.5.35 with #3940, whose price is derived, not an i9 stage price).
- A hole is **possible** only if equal inputs imply equal outputs on every exhaustive small block. This can
  refute a signature. It cannot prove one, and says nothing about cost.
- A hole's **budget** is what the best program without it costs, less the best program with it free, less
  the bar. The bar is 3% of the route's CPU. The budget charges everything the hole itself must do.
- Budgets are forecasts from fitted prices, not bounds. A floor on a body is a bound only where stated.

## Order of work and stop rule

1. Controls: the pricer must rediscover #3940's signature as affordable, and must reject #3993's.
2. Rank possible holes by budget per element. Match each with `dead-ends.tsv`.
3. Write bodies only for holes with no recorded body, or where a recorded STOP's binding cost has gone.
4. A body goes on only if exact on the exhaustive suite and on all 233 Open blocks, and if its counted work
   at measured prices is inside the budget. Constructor first. At most three bodies, one rescue each.
5. If every body fails, record the budgets and the reasons, and stop. No i9 run is asked for on a paper pass
   alone. Local timings are VM forecasts and are labelled so.

## Body 1, frozen before it is timed: nested strip composition

**Hole:** `strips + byte counts -> bands + dictionary`. Today it is the arena, right-end elimination and seal.

**Body.** A node is an interval of rows and a displacement. A strip whose image lies in one strip is composed
with it. One that straddles is cut into child nodes, composed in the same way. An image gap then follows
composed nodes and is cut only where its rows part.

**Nearest records.** `open-strip-chain-precollapse` (17 December) found the same 272,487 exact chains and
stopped: finding them cost 85.3 ms on x4 against 71.6 ms saved, and elimination still ran. The memoised
strip-interval DFS in `2026-12-17-neon-moonshots.md` copied exit slices up each chain. This body composes on
containment (83.2% of strips), runs no elimination, and stores one displacement a node.

**Counted first** (exact on 233 of 233 blocks): 858,878 nodes, 1,052,020 compositions, 446,349 hops, against
1,802,974 arena nodes and 2,668,970 steps.

**Gate.** Same worker, same strips, same block, paired and rotated, VM. Shipped = node build + elimination +
seal into bands and dictionary; body = everything from the strip list to the same bands and dictionary.
The shipped span is 47.9 of 268 ms on the i9 at x1, so 3% of the route needs a ratio of at most 0.832.
- CONTINUE: ratio at most 0.80 on Wikidata and at most 0.90 on held-out distinct blocks, default and JCC-32B.
- STOP: above 0.832 on Wikidata after one rescue.
- Exact: the same first-return map and words on every block, checked in the same run.
- A VM ratio decides only whether an i9 kernel run is worth asking for.
