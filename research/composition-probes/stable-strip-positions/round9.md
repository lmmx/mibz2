# Round 9 · supply positive B before choosing any terminal

[36 prices](results/prices9/prices.md), [ranking](results/prices9/rank.tsv),
[ledger](results/prices9/ledger.json), [calculator](round9_prices.py).
Use `python3 -B "$P/round9_prices.py" "$W/new-prices9"`.
322 proposals across nine rounds. Control [H81](H81.md).
Carry only its paper price over X72, yielding a projected
124.348316 ms on ×4. There is no hardware result in the
reference or the estimates.

## Accounting

The references for the two removable sites are [P63](P63.md)
and [P67](P67.md), [F and L names](P64.md), [seams](P65.md),
[traffic](P66.md) and [sentinels](P68.md). No credit for a
change in BM8, an emit improvement or a different tape. The
same historical conversion as [Round 8](round8.md) applies.
One quarter U per instruction, 14 per branch miss. Across
the two layouts and two call boundaries keep the smaller
observed instruction and miss exposures separately.

* 375,526 S at 26 instructions gives 2.441M U for the
  common S install. This **includes** mass accumulation
  and the transfer back to the scan. Replacements which
  still scan must put those costs back.
* Removing the I scan buys another 12 instructions per
  S and 1.727M U of conditional miss charges. The new
  endpoint, prior width, guard, test and end check are
  separate debits. 116,078 of 245,781 positive I still
  need an actual splice costing 10–16 more instructions
  than the previous tail append. This is an estimate,
  with two neighbour repairs and a computed B link.
* A two-word F01 record can omit two old scatter fields.
  Its new Y sum must advance on every S including zero
  increments of the thin prefix. A two-word offer costs
  about 14 additional instructions on each S for previous
  rank and width, counter, packed address and store. One
  fifth-word option adds a dependent next load. Charge
  8,427 active bytes, 29,952 byte tests, 481 discarded
  firsts, all 8,291 real slices or 7,255 markers, and the
  cost to advance each ticket. P65 jump miss estimates
  use 70% two-bit predictor, 30% seven-bit history.
* In F names the positive B link is a pair of ordinals.
  A is appended one occurrence late. Charge 4.25 extra
  instructions per S there, and .9 per S plus 1.3 per G
  for widening the G record. Allow 3 fewer instructions
  at each of the 101,221 G insertions where both neighbour
  names are now available. In L names maintain byte-local
  heads and two prior B names with seam repair even when
  the resulting I is zero.
* P66 charges 60% warm and 40% cold data deltas for the
  closest address pattern. Additional shifts, dependencies,
  unmatched raw accesses, pressure and fallback allowance
  are explicit. These estimates are fragile. The spread
  is a 20% stress in opposite directions. The free column
  removes every credited operation at zero replacement cost.

The nine U cases attack B and retain the image visit.
Best U91 saves just .074739 ms. M97, the strongest case
retaining the L name, saves .197165 and has a negative
lower stress bound. The W cases replace the seam or
scan with masks or an implicit advance. None displace
the V cases. The two best V91 and V92 both eliminate
the complete visit and its temporary id field. Each
still needs the smaller two-word sparse lookup view and
the newly produced tickets. They use the original 5s
header and the existing 3s+3 grant. They free no reserved
memory. The first drives a series of slices, the other
a single stream with forward jumps. Choose just those
two. Do not select after seeing any new code generation.

## Decision rule

Use [the same control and checks](screen.md), pinned
compiler D/J, one training stage and one worker comparison
per slice. Compare **raw** incremental prices with H81.
Use the Round 6 deleted-copy adjustment only against
stock. Require over .15% reduction in each of nodes,
coordinates through seal, through edit, full middle and
held worker total, independently in both layouts. Any
miss stops the design. Report the distinct corpus,
issue, doubled miss and original comparisons regardless.
No reheating a failed arm and no physical request here.

Require exact equality of every original decision and
byte, on all 431 Wikidata and 142 c06 blocks. Same three
whole calls at ten threads including ×4, same 1,606
mutations in both builds, full suites and targeted
geometries. Require identical H81 projection after
mapping S by stable byte position in the test reader
and fixing every other id. The F01 pair must recover
every H81 Y, rank, X and width. Compare the raw H81
tape, band semantics, RLE1 hits and unprojected route
to the existing oracles. Test first and last slot in
both orders, repeated partial trims, width 32,768
and the 32,769/65,536 joint overflows. Keep recovery
and all old eligibility in force. No modified unsafe code.

## Decision

[Paid V91](V91.md) and [V92](V92.md) both reproduce the
relabelled controls. All four paid-library checks passed
342 tests, 7 ignored each, and the separate ignored
acceptance test returned 838,800,784 bytes with exactly
932 Programs in all four. All targeted suites, external
responses, cold paths and whole bytes matched. Neither
qualifies on the training or held costs. [P69](P69.md)
finds an 18.4M to 22.9M instruction increase in L against
a 7.6M to 11.5M saving in F. Both ticket forms also
increase stack traffic. Keep H81, including its S visit,
as control. No change to the single registration.
