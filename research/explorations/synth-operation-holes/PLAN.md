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

## Part 2, frozen before any links -> output candidate is priced: copies in place of visits

**Hole.** `Links -> Output` (chase, spelling, RLE1, CRC). Both routes, as before. `10t_direct` is primary,
because the target is fresh `decode_parallel`.

**Floors, charged to every body that writes the output:**
- first touch of fresh pages, on `10t_direct`, at the cost map's own page price;
- CRC at 0.0481 ns/B;
- byte stores at `word_copy_chunk32_byte`.

`10t_par_fused` recycles its buffers and pays no first touch. These floors are charged so that no candidate is
credited with deleting them.

**Census first** (`links/copy_parse_bound.py`, `census/src/bin/adjacent.rs`). Copies are 42.5 bytes a phrase
under LZ77 against 7.89 bytes a visit. Copies the bands can see are 16.7 bytes: they come from an adjacent row,
and last only while the rows stay adjacent. On Open's own tour, copies from an already written adjacent strand
leave 68.6% of visits chased and 62.4% spelled.

**Candidates:**
- A: adjacent-row copies, source already written.
- B: adjacent-row copies, either side, as a ceiling.
- C: an LZ77 parse given free, as an oracle.

**Prices.** Savings come from the cost map's stage weights at the new chased and spelled counts. Added work
is priced at atlas primitives:
- a position store per chased visit;
- three chase hops a copy: neighbour position, source log, resume;
- one log read and adjacency test per absorbed visit;
- the copied bytes.

The census ignores lanes and nesting, so A and B are optimistic.

**Rule.** A candidate goes to a constructor screen only if its optimistic net saving on `10t_direct`
exceeds the 3% bar after floors. The screen is frozen here before it is built:
- a safe-Rust kernel spells the captured tours of all 233 blocks, and a held-out distinct-block set, exactly;
- paired and rotated on the VM against the shipped emit, fresh output;
- CONTINUE at at most 0.90 of the shipped chase + spell on both sets;
- STOP above 0.97 after one rescue;
- instructions and simulated mispredictions are reported beside time.

If no candidate passes on paper, record the budgets and stop.

### Part 2 screen, frozen after pricing and before any timing: twin copies

**What the pricing found.**
- Census A follows full rows, which Open does not hold.
- The copies Open can follow are twin copies (`census/src/bin/twins.rs`). Ranks x and x + 1 are twins when they have
  the same word and consecutive links. A copy continues while every step is a twin.
- Every copy in that census is asserted exact.
- With the twelve lanes, 76.0% of link reads and 74.4% of spellings remain.
- The frozen scheme passes this at 18.99 ms on `10t_direct`, against a bar of 10.58.
- That scheme omits work that every chased visit then does, so it is a deviation, recorded here:
  - log its rank;
  - scatter its rank to the visit;
  - look up the visits at x - 1 and x + 1, wherever a twin bit allows a copy.
- Charged on the chased visits alone, that work bounds the cost from below.

**Measurement.** One kernel, safe Rust, run on the real links and words of all 233 blocks. The words become codes
of a deduplicated dictionary, and links are the next retained rank.
- **plain:** the twelve-lane round-robin chase, as shipped. Anchors are m/12 apart from the root. Each step reads
  a link and writes a code.
- **probe:** plain, plus:
  - the twin bits built in wiring;
  - at every step, the rank log store and the visit scatter;
  - the two neighbour probes, gated by the bits.
- No copies are taken, so probe does strictly more work than a twin chase does at each chased visit.

Paired and rotated, one worker, on this VM. Reported beside time: instructions and simulated conditional mispredictions
(callgrind, 14 blocks).

**Rule.** Projected added cost = (probe - plain) / plain × 42.64 ms (the shipped chase stage on `10t_direct`)
× 0.760 (the chased fraction).
- **STOP** if it is at least 17.59 ms: the frozen saving of 28.17 ms less the bar of 10.58.
- Otherwise, build the full copy kernel and run the part-2 screen above.
