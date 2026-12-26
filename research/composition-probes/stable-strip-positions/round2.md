# Round 2, retaining the shipped contact loop

[30 prices](results/prices2/prices.md) · [cost terms in ns](results/prices2/ledger.json) ·
[rank and constraints](results/prices2/rank.tsv) · [calculator](round2_prices.py)

E7 missed by more than register and copy improvements can repair.
Hold both the elimination implementation and its safety invariant
fixed. Investigate the work before the very first contact, including
ways to avoid contacts. W1's review at #4097 remains separate. These
prices and the next builds are against the **same stock control**,
without W1. The investigation has one i9 attempt in total.

## Four observations before ranking

- [P5](P5.md) found exact matches without the earlier two-way merge
  discovery algorithm and without treating an approximate match as a
  new interval. All coordinate candidates pay for the extra raw F sum.
- [P6](P6.md) separated the two builder loops. The two gap decisions
  account for 93% of the builder's simulated conditional misses.
- [P7](P7.md) gives the opportunity cost of finding matches in both
  directions. Visiting the L records backwards rather than advancing
  changes which matches are available before the domain write.
- [P8](P8.md) strengthens the correctness check and narrows the price.
  Only adjacent literal cuts vanished. No gain for changing LONG,
  editing, MTF, the number of retained rows, chasing or spelling.

## Reproduction and rates

Run `python3 -B "$P/round2_prices.py" "$W/round2"`. Use a new
directory. Shares [the first calculator](prices.py) and
[price convention](round1.md) including the dated overlap and
ten-thread scale. The first calculator's new render entry point
reproduced every Round 1 output byte. Use the full direct stock
counts to scale the P5/P7 **training** deltas on strips, nodes,
steps, and bands by each corresponding exposure. No held change
enters selection. Charge the original 12 B copy separately at
0.022 ns/B. Its best case is 0.045. Record a width/tape or path
failure against the entire strategy.

The total per-incident-node credit is 62% of the remaining setup
time, prorated by actual nodes saved. The other 38% stays for
inspecting every original strip, the byte cuts, ranks and scatter.
Grant full proportional saving only as a ceiling. Assign 2.181 ns
to bottom per eliminated terminal and **only 3.25 ns** more per
eliminated literal at seal. The latter allows about 16 core cycles
for two link reads, a width check, one empty word, destination, one
band write and loop updates. This is a design estimate. Give back
the rest of the old average 9.3 only at the ceiling. Keep the 3.76
per launch, nothing for changing the link count. The P5/P7 gross
budget is intentionally looser. No double credit in the ranking.

A tick is 1/4.881 ns, four simple independent instructions per tick
and a missed conditional 3.65 ns. Use the smaller observed D/J
count for each targeted G or I decision in Z. Price the extra
provisional writes, selection dependencies, inactive slots and
memory pressure separately. J1–7 use the image's 36.6% share in
P6 plus an assumed 10% for scatter when both disappear, retaining
explicit costs to write the links and close the seams. No assumed
saving in the lane loop from smaller scratch.

For H and X charge table clearing as hot writes, 4 issued
instructions per F update, 11 plus one tick per key selection on
the monotone rule, a partial locality charge for overlapping
addressable table probes, and independent terms for each miss
class. 1.10 misses per hit on detection and 1.07 per dead
slot are heuristics. A direct predecessor chain also needs a
dependent read on every surviving B. Two-sided incidence discovery
pays the extra records, actual affected paths including long paths,
and separate live A and B enumerations. Q charges stock on the
116 refusals. The repeated 0.1 ns/B increment in one-sided hints
is for prepends, charged even when a tape join is avoided.

All new instruction prices and locality charges are assumptions,
including the amount of issue overlap and the effect of layout.
The [training inputs](results/prices2/training.json) and the named
terms in the ledger expose each one. Alongside the best case, use
±20% opposed changes for sensitivity, no confidence claim.

## Selection, before building

1. **Z3** (+0.356 ms, +0.172 to +0.540). Delete the front-to-arena
   triple copy. Try unconditional G and I slots, overwrite immediately
   for zero gaps. Smallest safety and equivalence burden. Tests
   whether a scratch slot can substitute for a decision in each loop.
2. **H10** (+0.336 ms, −0.622 to +1.192). Highest-priced multiway
   design. Disjoint low-bit hints with exact start/width checks,
   two live bitmaps, resolve paths once and build only surviving
   nodes. Some strips disappear all the way through wiring. It can
   miss badly on incidence discovery. Do not substitute the old
   chain merge and walk, repeat it or enter partial pieces.
3. **X1** (+0.304 ms, −0.313 to +0.870) reserved for the strongest
   one-sided design. Reverse strip issue, consume the future match
   before it acquires an A node, erase its partner's B slot. No path
   discovery or walk. Reconsider only the choice to spend this
   third build if Z3 or H10 supplies a binding objection. If a
   stronger path already passes, prefer testing what it still
   reconstructs over tuning a weaker neighbour.

Use [the same predeclared gates](screen.md) with specific prediction
and correctness details before each paid body. Tops are separated
by much less than their uncertainties. No rescoring a failed design
under the other layout. Searched earlier evidence including
`gap decision`, `masked gap`, `zero gap`, `exact span`, `phase split`,
`strip table`, `position hint`, `terminal ordinal`, `monotone matches`
and the P5 terms. Respect the original [prior exclusions](round1.md).
