# Charged screen before implementation

Results from `ceiling.py`, default release 1.99.1, cloud Xeon 8573C, Linux 100 ticks/s, 4 CPU quota. Five fresh serial BzReader calls per arm alternating order, equality against lbzip2 after each timed read. T is uninstrumented. C and E are medians of per-call sums with clocks in a separate diagnostic build, whose extra copy and record census stay outside C and E. The supplied-output charge copies all inverted bytes into a new vector per block. The AVX2 fill and 32-lane T0-prefetch walk were present with identical instruction counts in the two disassemblies. These are noisy screen prices, not additive predictions of streaming wall.

| train | fallback blocks | M rows | T ms | fill C | walk E incl join | supplied copy | C+E budget for 5% |
|---|---:|---:|---:|---:|---:|---:|---:|
| text-x8 | 56 | 48.97 | 498.92 | 63.24 | 159.18 | 7.32 | 197.48 |
| pattern | 112 | 100.40 | 431.22 | 35.29 | 280.44 | 14.38 | 294.17 |
| enwiki e | 108 | 95.69 | 799.14 | 103.81 | 333.39 | 20.96 | 397.25 |

The e windows have 109 complete blocks, 108 calls to Segmented::invert_runs. Count only those that reach it. On text and enwiki the paired layout including 256-row bucket rounding and 8,224 extra bytes/block projects 35.34% and 34.84% less table storage. At most 965,280 rows after padding (900000+256×255), below 2^20−512. The unchanged hop price and 20 MiB spill multiplier in plan.py still charge a spill at ten full tables. As a separate optimistic sensitivity only, if 360 ms × (1−0.2273/0.6489) of contention disappears, charging extra 0.5C, 1 ns/row extra walk and even the copy leaves 146 ms (22.1% of 660). This mixes VM overhead and physical headroom deliberately as a hurdle. At least (31.62+48.97+7.32+33)/360 = 33.6% of the excess would have to disappear. Low-pressure paid limit 278.03 ms on text and 546.50 ms on e. For a paired measurement the limit is 1.25 times its matched control. A working-set change by itself is insufficient.

On pattern, `witness.rs` followed all 100,400,000 entries including every row predicted by a translation, checking addresses and bytes. Just 44,427 non-copied steps. At 32 B × 812,097 records across the call, 50 ns per record plus 100 ns per step and supplied copy costs 59.42 ms. For full blocks 7,280 records collapse to 252 bands. No assumption of a global period or divisible block length.

Both screens license implementation. First screen the sparse route below 1/64 records/row with a hard step and search budget, then paired links on dense refusals. Frozen thresholds in PLAN.md stand. No parallel prediction from the single-worker totals.

## First paid screen and bounded rescue decision

The clocks count only rows charged on both arms. The first Wikipedia comparison stopped at the identity check. Its baseline included an 86-row runt outside the candidate gate. See the kept incomplete row. Compare only eligible rows on both for stage prices (107 e blocks), retaining *all* blocks in every whole call. No other filter. The first text constructor costs 240.69 ms vs 75.12, while the measured walk costs 214.31 vs 197.41. C+E ratio 1.730, over 1.25. Reject the per-three-link loop. On e the constructor also exceeds the entire available joint margin. A constructor at parity with the matched text control would leave about 17 ms extra, inside the 25% limit. Try one variable-length store per six links using the same spare address markers. Test the same rule against both cohorts with C+E the geometric mean of five paired sums. Where constructor parity cannot pay for the measured walk, a constructor-only change is insufficient. No held data seen.

## Packed cursor rescue

Six-link u128 stores reduced C to 161.92 and 269.48 ms but C+E still failed (1.620/1.547). Objdump shows a wide multiply plus high-half multiply per record and double-precision shift. With that consumer, median matched allowable construction is just 59.34 ms on text and 136.44 on e. Change both costs. Maintain the next three destinations packed in a u64 per character, advance with an increment indexed by record length, and derive the high half of the six-link store by addition and shift. Carry a nibble address after prefetch so the next read need not multiply again. Coarsen F bucket alignment to 512 rows so a table indexed by nibble address shifted by nine still fits in 10 KiB. Charge the larger padding and all 10 KiB. Same five-pair rule. No held data consulted.

## Last dense screen

The first packed-cursor differential check caught a missing low nibble on an even six-entry write (length 6, origin 0). Discard that version. Restoring the low four bits of the fourth value before the shift passed both suites before timing. It failed the price test, C+E 1.837/1.770, even with a cheaper high-half calculation.

One final different mechanism. Separate short-record expansion and packing. Stage bounded, uncompressed runs in a small hot buffer before packing adjacent pairs in a regular pass. Eliminate per-record varying-width shifts, crossing branches and carries in the inner fill. Charge the extra round trip and 8.5 KiB staging. Keep the original 256-row consumer. The first consumer's median 214 ms left roughly 64 ms of the original 278 ms text budget and the e median 424 ms left 122 ms of 546.5 ms. At shipped fill cost this just fits. The matched 1.25 test and 5% scenario floor still apply. Stop dense work after this design. No held inputs seen.

Sparse candidate frozen at the first guarded build. Timed training pattern wall ratios 0.286 serial, 0.421 at request 4. Six paired fresh process rounds. No other improvements creditable to it unless the guard actually fires. Held decision on the first ten paired rounds of phase, source, h, random and Wikidata at 0 and 4. No fitting to these controls.

## End of the page-link budget

The staged transfer improved to 1.457/1.414 of shipped C+E at 35.09/34.61% less table storage. It still fails both 1.25 limits. Four dense designs tested. No more packed variants, no selection on held controls and no hardware request for them.

The remaining sparse controls will also be measured with the existing block-worker reader explicitly set to six and ten, plus the default planner at ten. Only training inputs enter this additional local diagnostic. This VM's four CPU quota oversubscribes it, so even a large effect cannot establish a physical concurrency result. Same process pairing and A/A control, six rounds per input, no change to the hold-out decision.

### Check the direct streaming alternative

The five-pair text C+E interval for the last version is especially wide at [0.936, 2.268]. Preserve its C+E failure. Close PLAN's direct 5% alternative on the unchanged staged design using the same new reader harness on training only, 6 paired fresh calls plus A/A at explicit six and ten workers on text and e. Require 0.95 or lower on both inputs at ten for this route. Do not combine it with a result under the different original stage predicate. No refit.

## Where a different constructor could still matter

The paired family above is closed. The existing 16-bit product in [#3513](../tiled-lf16/README.md) poses a separate constructor problem. Its fixed-address [prepared walk](../tiled-lf16/data/bounded.txt) was 0.919 [0.798, 1.058] of stock thread CPU on text and 0.832 of the distance walker. Its [paid run](../tiled-lf16/data/paid2-packed-train/results.txt) was 1.181 of stock with a 1.912 build ratio. Those were different inputs and a different build. Use the first as a sensitivity, never subtract medians of disjoint samples as a speed claim.

At our 159.18 ms baseline E that point estimate would free 12.97 ms. A 5% serial whole-call target requires 24.95 ms, so the new C would have to cost at most 51.26 ms at that E. A constructor with another pass may still merit investigation for contention if it stays close to current C. For example, at 0.50 ns per record to count, 3 ns per directory entry and 5 ns per boundary-crossing row, extra work would cost 10.08 + 2.41 + 0.95 ms over a fill at parity. That nearly consumes the prepared advantage. A 5% high-pressure CPU gain would then need about 34 of the 360 ms excess to disappear. This is not a time prediction for any actual machine. A 16-bit constructor needs its own scope, pin, charged prior comparison and fresh evidence. No additional paid page-link version follows.
