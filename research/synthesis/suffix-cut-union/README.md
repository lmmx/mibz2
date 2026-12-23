# Union of suffix cuts across mixed Rauzy winners

## Frozen question, 23 December 2026

Investigation grothendieckian-synthesis--suffix-cut-union, form (d).
Can the union of old cut coordinates on both lists discharge a whole
mixed-winner run without new names, a rank oracle or intermediate lists?
Can overlapping reads alone buy 3% of the whole decoder?

Use 0164e72d0a7fc7e0924d649e4dd2917b80239f30 throughout. Use
`src/open/endpoint/out_scratch_flat/retained.rs`'s model with LIMIT=16
and the no-spiral step in `src/open/endpoint/out_scratch_flat.rs`.
See the 20 December decoder algebra, bulk-operation, CEGIS and Lean-cost
journals, LeanBwt/{Elimination,Cost}.lean, 19 December atlas paper pricing
and 22 December Ψ closure decay. Contrast the 8 December exchange
(1812-claude.md staircase), 10 December endpoint-packed suffix splice
and dead-ends.tsv rows 171 and 185. Keep exactly the old final bands.
No whole-list recompression round, single-winner restriction, second
induction or positions-first walk.

One reference search over suffix lengths bounded by 2, 4, 8, 16 and 32
old names per side. Test disjointness and refine weak guards on exhaustive
small exchanges, including equal widths and self-closures. Permit one
further family if a counterexample or bottleneck suggests it. Require
the full named state at each checked boundary and the same puts as scalar
steps. Check every primary on small arbitrary columns, including disconnected
cycles, through n raw bytes, RLE1 and CRC-32/BZIP2 or error. Reuse the
interval-cut-position-census preparation on bench-data a0692452b6, all
233 Open blocks (117 train, 116 held out). No fitting. Reproduce 2,668,970
steps. Any discrepancy voids that evidence until explained. Count input
discovery, fallback, scratch, output scatter, word work and chain depth.
One census and one independent replay, each under 20 CPU minutes, no
timing comparison, kernel, queue, spending or adoption. End by 11:30 UTC.

Price S* 99.13 ms Wikidata ×4, 10T, marginal 0.104 wall ms per CPU ms
(plan.py, single changed stage). Gate 2.974 ms saved after all costs.
Even free alignment would need to remove about 60% of 4.50 ns per
step (i9-prices.json, elim_step_l2_v6, excluding puts). For the narrow
read-overlap hypothesis alone, let each saved level refund this entire
price and initially give every new operation zero cost. Reject this
hypothesis if even this allowance falls short. Separately price an
optimistic full rewrite and state its required residual cost, whatever
the outcome. A new primitive with no price is an unknown, never a paid
win. This is a conditional model and mathematical result only.

### Guard refinement and last family, before corpus scoring

The first exhaustive check (Rust 1.99.1, safe standalone union.rs)
rejects testing only x ≠ y at each apparent intersection. Top [1,2],
bottom [2,1], both unit widths. The first tie retains 2, so the next
two tails are both 2. The simultaneous overlay incorrectly predicts
(1,2). The next language has a prefix-wide disjointness guard. Test exact
ID comparison and conservative two-mask rejection (bit ID mod 64).
The former can pay a quadratic number of comparisons, the latter can
refuse useful batches. Small outputs in small.txt.

The two independent list loads per round may lose on imbalanced suffix
widths. The last family is an oracle segmentation of the *same* scalar
trace. Minimize summed max(touched top, touched bottom) by a shortest
path through all legal windows bounded by 32 distinct names per side.
Also optimize that cost with a per-window surcharge of one level. Include
self-closes via a scalar arc. Establish a finite ceiling, charge its own
discovery and distinguish this from constructing the batches online.
Use exactly the same objective and gate.

### First census and replay lock

84927b416, 233 blocks × 10 plans, all exact. The first TSV called the
live node count (816,102) "bands". Those nodes still split at byte
bucket boundaries. The replay labels that field final_nodes, adds the
sealed band count, checks every individual put against the scalar word,
and adds both optimum paths. Compare the first 26 fields of every
original row numerically. Output is kept once, with every original
counter. The DP arms use k=0/1 to denote per-window tax, always exact
guard with at most 32 names per side. Their extra census pass includes
another complete scalar reduction. Small replay passed.
