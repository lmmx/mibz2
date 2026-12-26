# Round 3 · what the edit reconstructs after W1

[39 paper designs](results/prices3/prices.md) · [all terms](results/prices3/ledger.json)
· [selection table](results/prices3/rank.tsv) · [replay](round3_prices.py)
at `5faef4c64`, before any body in this round. Walk through [P11](P11.md)
to [P16](P16.md) in order. No additional hardware attempt. Compare
increments to W1 as a conditional design point. Nothing here upgrades
W1's physical status or substitutes a new binary under #4097.

## Scope

Stays inside the direct rank-to-Program route. No effect on the run
front, ownership, worker traffic between plan and finish, the command
format, spelling or the fallback. No new unsafe, access to private
machines, CPU tuning, stored index or profile-guided compilation.
Current master `a60552acc` changes only docs and release records over
[P9](P9.md). Retain the controlled A/B base `935239c7f`.

Earlier work checked via `frontier.py evidence` includes J(a,2),
BWT rank intervals, chunk cursor, prefix interval, spill cuts,
retained LF, packed band, D5, stable rank, quartet mask, interior
quartet, long hash, duplicate LONG and raw_mass. See in particular
the [old single-hop queries](../bwt-interval-rle1-tilecrc-spell/findings.tsv),
[width tickets and CRC grants](../../../frontier/atlas/products/2026-12-20-carried-facts.md)
and [wire endpoints](../../../docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/band-weight.md).
No re-entry of stopped visiting orders or ticket/marker products.
Q3 uses the finished queue in place while it is still live. B4
gets the first three symbols from the actual retained words. Both
are impossible on a word stream already rewritten by RLE1.

## Method

Use the same [wall translation](round1.md), applying W1's paper
saving of 0.564088 ms to the 125.757 ms reference first. Use the
mean D/J frozen *training* event budgets of the affected regions
as absolute internal accounting units. Use 4.881 U/ns as a nominal
conversion and scale by the ratio of bands 826,786/398,488. This
is a rough cost yardstick. It cannot identify physical throughput.
The historical release-cost table has no calibrated direct RLE
query, and launch/queue work can overlap. Specifically:

* Spend up to 4,097,487.875 U on the full query envelope, including
  2,987,271.375 U for the global bounds. Debit the new probes by
  count, including conditional directions, source ranks, second
  hops, dictionary accesses and exit branches. Keep the cost of
  suffix hits, cap and locator, setup, hot and cold code and any
  rank lease. Ir/4 and 14 per conditional miss are the same as
  [before](screen.md). The other unit amounts are assumptions.
  For example an active mid-level hop charges 10 instructions,
  2.35 locality and .75 dependent-use units, plus range/dictionary
  choices. The first draft charged flat variants for a link but
  omitted the literal continuation test. Adding 2 instructions and
  .15 misses per first test, plus third-shape handling, reduced B4
  from 0.274 to 0.234 ms and Q8 from 0.257 to 0.218 **before** build.
* Grant 907,278.25 U for suppressing the old J1 construction. This
  is the whole before region including shared spills, deliberately
  generous. J1 is still needed on the fallback. Account separately
  for its possible reappearance after inlining in B4.
* S uses the [measured event envelopes](P16.md) for append,
  comparison, scan and common work. S6/7 attempt a single pass.
  Both must keep enough source bytes for a crossing quartet. No
  new proof of RLE admission or storage transfer is free.
* F covers the [actual Band body](P14.md) and 80% of its extra
  iteration. Pay the loss of W1's old plain-AVX2 credit (1.137
  core-ms per file), portable cursor and refill work plus [scratch](P13.md).
  Even F1 loses 0.153 ms relative to permitting Q3 on its own.
  F4 explicitly makes a copy to release front capacity. F8 leaves
  the remaining Band consumer and cannot erase the whole product.
* Stress both removed and additional costs by 20% in opposite
  directions. For a loss the overlap discount is zero. No credit
  for a tie or for changes in the precise allocator trajectory.

## Selection and gate

Choose the leading independent physical queue strategy **Q3** and
the leading band strategy **B4**. Q2, Q4, Q6, Q9 and Q10 spend the
same queue opportunity. B4 tests the larger claim that the whole
retained prefix map can go too. Its adverse estimate loses. Keep
**S10** as the only possible third, separate question of duplicate
append and 16-start interior checking, if either prefix design
fails or if both leave this pass dominant. It leads the independent
seal set. No combination build. C1 is a conditional sum requiring a
separate positive S4 control which this selection does not supply.

Use [the paid protocol](screen.md). Exactly one prospective
training D/J profile per arm and one worker comparison per layout
for each of train, held and distinct. No candidate retries to turn
a loss into a win. Report original-stock and incremental W1
comparisons on the same events. Incremental screens require valid
exact results and lower U in both layouts at **both** the affected
boundary and whole middle on training, plus >0.15% lower U for
held plan+finish in both layouts. Publish the distinct direction,
issue-only and twice-miss sensitivities even on failure. A surviving
result here motivates follow-up, never a second i9 request under
this registration.

Replay to a fresh directory with
`python3 -B "$P/round3_prices.py" "$W/round3"` and compare against
`$P/results/prices3`.
