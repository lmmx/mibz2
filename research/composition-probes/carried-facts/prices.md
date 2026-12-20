# Units for the pre-kernel screen

All changes are x1 counts of operations. Convert them to core-ms with
the i9 10-thread column of the atlas primitives in `plan.py`. Use
`CostPlanner.predict` for the change at `10t_par_fused`, preserving its
4% overhead. Anchor to the measured #3772 plus the #3780 conditional
delta. Do this independently for default and aligned builds. Never
charge an entire old stage twice. Cap savings by the stage left on
the composed control, in particular the pass 1 and wiring debits
already implicit in that anchor.

## New units only

Time independent primitives without running a proposed decoder. Inputs
come from the first 117 Open blocks, in order, from the count run.
The trace contains compact symbols, split records, clipped widths, page
codes and copy sizes. Construction of the timing fixtures is outside the
clock. No primitive produces a usable set of packed decoder edges, a
valid spelling, a new arena, a decoded block or an end-to-end handoff.
The actual producer and consumer would have to reproduce those facts,
including refusals, before any transfer claim.

* For direct comparisons price the **paired incremental time**. Measure
  the old count update with and without an extra packed output. Compare
  dependent cursor address formation with base plus offset separately.
  No queue stores in either address unit. A counted burst, a sparse
  exception update, a width certificate, and three-way or scattered
  ticket issues are isolated operations.
* Test hot word type dispatch with and without the dependent width read
  on a LONG. Use actual page order and hold the short width, payload
  touch and returned sum fixed. Price only the difference. Charge tag
  production separately. A variable-size register packet unit has no
  chase or dictionary. Price it per aligned pair including escapes.
* For copy primitives compare a bounded 16/64-byte overlap schedule with
  forward 32-byte rounding on the actual PB6 size mix. Both have
  synthetic, already safe addresses. This is a vector-price unit only.
  Charge output-limit checking and the source tail separately. Isolate
  this unit with AVX2 enabled on both sides, matching the target-feature
  context of PB6. All other price units use the plain release target.
* Synthetic linked-record traversals price a two-ended final walk versus
  a single dependent L2 load. A single dependent L1 load supplies a
  core-speed exchange rate for other new scalar and vector units. Use
  the measured 10-thread atlas cost of the matching dependency divided
  by its local median. Scale matched differences, retain negative prices
  only for avoided work and disclose cross-machine uncertainty. Exclude
  a speedup for a pure added expense, even if a differential is noisy.
* Use the existing primitives directly where they suffice. Stop prices
  can favour the challenger by leaving extra checks free, and must state
  what was omitted. Use a positive budget for writes, branch work and
  fallback for any survivor. No full-kernel comparison until after the
  ranked screen.

Timing protocol uses Rust 1.99.1, one pinned CPU, all data built
before warm-up, one warm pass per unit and 11 rounds with rotated order
and alternating direction. Use a paired median of differences on units
sharing a fixture. Archive the raw measurements and coefficients used
in the forecasts. No local working-set measurement replaces the i9
miss curve.
