# Round 6 · source the word flags in strip order

[34 prices](results/prices6/prices.md), [all terms](results/prices6/ledger.json),
[ranking](results/prices6/rank.tsv) and [calculator](round6_prices.py).
Reproduce with `python3 -B "$P/round6_prices.py" "$W/new-prices6"`.
209 prices in six lists. No production changes. The physical
request remains W1 at its single pin.

## Question and scope

Can the exact RLE1 count positions currently found by scanning
dictionary words and replaying two auxiliary lists be supplied
while the original arena is being built? P30–36 show how to do
it using the stable F order. The projection needs no pass over
all raw rows, no new dense ordinal lookup and no modification
to the preceding front. It still needs a way to obtain Y, the
sparse pieces, the existing Q3 prefix and the exact old edit.
Different from S10 or a faster SWAR scan. This removes the
entire second inspection of spelling content for flags on
successful projections. The band entries and dictionary are
still required. No change to any of the six stopped families.
Earlier evidence searches include partial LF, raw quartet,
diagonal interval, bucket boundary, adjacent image, image
width, boundary ordinal, thick ordinal, rank quartet, hit
projection, sparse quartet, flagless and suffix length.

## Units and selection

All credits and issues assessed on 117 training captures and
then scaled by strip exposure (754453/375526) and 4.881 U/ns
as in R4, with the same overlap. The alternative band scale
and all inputs are in the ledger. The projected control is
124.928 ms after paper W1 and Q3. Train credit 5.266M U from
P37, plus .484M for the removed triple copy at .022 ns/B
(.045 for the ceiling). Opposed 20% stresses as before. No
claim about measured speed, latency or hardware counters.

- [P38](P38.md) sets the 29,952 boundary visits and 2,742
  active bytes. Charge 20 instructions per boundary, 83 per
  active byte before joining. Local joins have 17,426 pair
  and 2,509 third tests at 28 and 22 extra instructions plus
  33 per actual pair and 36 per triple. Charge the larger
  two-bit or history estimate at 14 U and 60% branch risk
  on the two advancements. Pay separately for the suffix
  filter and interval control. Each checked lookup of an
  original D charged by the layout. Compare global and
  independent joins, other suppliers and false candidates.
- [P39](P39.md) prices the additional producer misses at
  60% warm and 40% cold on the borrowed triples. Count
  issue for every extra word and guard. The table in the
  ledger lists the memory case, L and F issue increments,
  incremental D issue, additional stack operands per strip
  and serial dependence in U per strip. [P40](P40.md)
  permits temporarily reusing a word on unlinked S nodes.
  Fully charge the same 35% P17 adverse BM8 contingency
  (.739M U), plus 1.4 instructions per band and nine per
  Y lookup for residual movement. Every actual change in
  unrelated functions remains charged in the comparison.
- Use [P37](P37.md) .528M for full comparison-select
  projection, .856M for branching, local pressure, mode
  branches, entry, exit and overlap tests separately.
  P34–36 calibrate filter, orientation and alternative
  representations. Negative-only designs still need the
  existing suffix and prefix tests. Their partial interior
  credits from P32 are insufficient on the central transfer.
  G65 and J65 add another envelope test or per-point scratch
  to F01. Both strictly lose at identical credit. Exclude
  these add-ons from independent builder selection.

Choose the two highest independent builder prices, F01 and
F03. One keeps the exact two-word scatter, reads the raw
triple on sparse access and uses a pending node. The other
pays a wider scatter to make each access self contained.
No third arm for a different probe count or layout.

## Gate before building

Apply the [comparison protocol](screen.md), in both D/J
layouts with pinned rustc 1.99.1, stock and incremental Q3.
Charge + (3 − 12 × .022 × 4.881) × S to issue U at every
candidate boundary including the deleted bulk strip copy.
Every fallback retains its real costs. Include all new
work in construction through edit and the middle. Require
lower corrected U by >.15% on **each** of training
construction through edit, training middle including chase,
and held worker plan+finish vs Q3 for both layouts. Report
unadjusted, issue-only, doubled misses, original stock and
distinct data, also on failure. One run per predeclared
comparison. Any failed gate stops that arm. No relinks to
seek a different outcome. All successful projections must
remove **both** lists, the interior and suffix tests and any
separate strip copy. Keep the original LONG table decision,
full graph, all edits, refusals and output. Report coverage
and caps, including old-route and old-scan work.

## Disposition

Both builds passed the primary software cuts. F03 also
has lower issue in both layouts on all three worker slices
and a better worst-layout reduction. Prefer it as the
conditional base for subsequent work, including the two
bounded recoveries. [P41](P41.md) reports why the result is
still sensitive. [P42](P42.md) rejects the perfect-select
opportunity alone. See the linked reports for raw and
corrected comparisons, output, new and old validation.
For pricing only, the next baseline is 124.928 − .301655
= 124.626 ms. No measurement of that number is implied.
