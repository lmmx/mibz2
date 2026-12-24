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
