# F34. Paying for a predicted follower

An initialized 128-byte copy can spell two words when they
fit, the next **final** ID agrees and there is room for a
second ID on this page. A wrong prediction writes only into
the space the current copy overwrites anyway. The provisional
extra bytes never advance the settled position on a mismatch.
Each code and every source byte must come from the current
Program. This [list of 47 choices](results/f34/prices-train.tsv)
uses training counts only, before any new decoder code.

## Where a check can be paid

[Fourteen consumers](follow_options.py) differ in the number
of adjacent IDs they need, the place they get the next ID, the
encoding of length, and whether they test the whole class or
only records with a live prediction. Exercise filters on span,
source band, destination width, fitted payload and available
space. Even a literal needs the actual follower ID. A repeated
first span does not establish an unedited successor. Keep
prediction data away from the seed for words longer than 128.

Use the original links once the chase has restored them. The
destination row known at insertion gives the location of
the first hop. Its low field gives the next location. The
high field there yields the actual post-edit ID at the sample.
Check the next page ID independently on **every use**. Count
failed lookups, unsuccessful fits, and empty or redirected
entries. No per-visit guarantee comes from the sample itself.

## Debits and bounds

* [Counts](results/f34/events-train.json) include 117 Programs
  and 105,295,270 bytes in the normalized comparison. Every
  changed grouped route, original landing, exact tail and
  new probe follows [the F33 checks](FOLLOW.md). The
  [event counter](follow_mass.py) requires identical D and J
  populations. Use the exit-seven terminal weight as the
  provisional cost when consuming an extra ID creates a new
  terminal exit at slot six or five.
* [Price](follow_prices.py) each removed short and LONG at
  full prior cost for the unattenuated wall ceiling. Give
  85% of the smaller of that CPU work or the grouped route
  difference plus 0.10 branch miss per displaced grouped
  exit. Do not separately grant ordering cycles. Charge every
  positive increase of exact calls and both exact visit types
  per block. Reductions in the exact path receive zero credit.
* Use the prior three issues per cycle. Price the stamp at
  the existing seal decision, including declined Programs,
  width, sentinels, span test, two link reads for one ID or
  three for two, source checks, copies and sparse holes.
  Use interleaved hop rates at the actual link footprint.
  Reprice all hops with serial costs in the serial columns.
  Charge any extra descriptor reads, changed stride, logical
  growth and positive change in split loads or lines averaged
  over four starting alignments. The space column is the
  largest added **logical** head size in bytes per block.
* Charge the extra equality, length choice and advance on
  all visits in the intended class. Estimate new misses at
  0.60 of exposed changes or 1.00 in the high columns. Include
  bounds at page ends. The consumer does not change the
  original CRC reads, products or fallback. Apply the normal
  overlap factor once on top of Offset. Stress the complete
  result with 90% saved and 125% added. The
  [full ledger](results/f34/prices-train.json) retains core
  milliseconds per x1, assumptions, and x4 wall estimates.

## Selection

All paid increments are negative. The range forecast
[−0.15, +0.05] ms for the leader holds. Selective sampling
beats unconditional Index. Two ID checks without fallback
lose 0.359 ms on D compared with 0.185 ms for Index.
[Independent arithmetic](follow_audit.py) reproduces the
[94 prices](results/f34/initial-audit.txt) and
[ranking](results/f34/choice.json) including the
hypothetical free consumer check.

| Training | Additional Many | Additional Look8 |
|---|---:|---:|
| First band span | ≥32 | ≥8 |
| Lookup pairs | 1,714 | 11,740 |
| Fitted predictions | 1,527 | 10,986 |
| Skipped visits | 105,078 | 245,614 |
| Of which LONG | 53,906 | 78,152 |
| Grouped heads displaced | 53,027 | 77,152 |
| D path reduction before tests | 2,955,267 | 4,975,877 |
| Consumer instruction bill | 4,432,157 | 4,115,623 |
| D break-even reduction in that bill | 2,692,467 | 2,789,805 |
| D / J free ceiling, ms | 0.447 / 0.457 | 0.696 / 0.709 |
| D / J paid increment, ms | −0.127 / −0.125 | −0.132 / −0.127 |
| D increment if all test instructions were free, ms | +0.082 | +0.063 |
| D / J with serial hops, ms | −0.167 / −0.165 | −0.405 / −0.400 |

Sixteen comes second overall with −0.128 ms. It has the
same consumer as Many. The two distinct consumers inside
the −0.20 ms threshold use a common 132-byte head with
one key and two one-byte lengths. Many loads the next code
in the shared LONG path. Look8 takes it directly from the
known group on exits zero through six. Both keep the
original continuation and seed semantics. The hypothesis
to check is whether instruction sharing is enough to
close the tabled gap. No third variant qualifies.
All results here are projections, with no hardware timing.

```sh
python3 "$p/follow_mass.py"
python3 "$p/follow_prices.py"
python3 "$p/follow_audit.py"
```
