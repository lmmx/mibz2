# F16. Can the same proof serve eight consecutive copies?

[The ordered census](ordered_groups.py) replays group entry on the edited
page tape, including every exit and the exact tails. Each F13 group has
an already-proved destination view. Each code below 8,704 denotes a short
slot and its width is the code shifted right nine places. An **original
literal** is more specific. Its high byte is 2 and its low byte is exactly
the output. Late one-byte edits have high byte 3. Being width one alone
would be insufficient for direct extraction.

## What the counts say

113 active training Programs, 12,302,408 visits and 10,084,645 literal
visits. The [extended replay](results/f15/full.json) checks identically in
D and J. A test here is a group with enough tape and destination space
even if it exits on the first code. The difference affects the price.

| Codes | Tests | Complete | All literals | Literal / test | Outcome changes | Narrowings avoidable |
|---:|---:|---:|---:|---:|---:|---:|
| 2 | 6,344,432 | 5,552,743 | 4,463,059 | 70.35% | 1,490,363 | 5,552,743 |
| 4 | 3,426,708 | 2,639,878 | 1,853,463 | 54.09% | 914,022 | 8,296,672 |
| 8 | 1,974,851 | 1,198,190 | 685,636 | 34.72% | 510,108 | 9,575,347 |
| 16 | 1,249,612 | 493,496 | 179,358 | 14.35% | 307,704 | 10,016,702 |
| 32 | 902,542 | 195,223 | 22,045 | 2.44% | 43,480 | 9,812,513 |

The final column gives a mathematical count for one narrowing per group
with a sufficiently large view. For 16 codes price a second narrowing at
eight and pessimistically charge one on every nonempty early exit.
32 codes would need 512 bytes of slack. With just 2.44% successful tests
and an extra 761 thousand shorts in exact tails, stop that size here.

At eight, 599,242 hits follow an earlier complete group. A new test
there sees 423,203 changes in 1,156,108 attempts. A separate first
literal gate creates 697,956 changes before its 474,245 second-stage
changes. Two four-literal halves give 605,370 and 272,877. A single
all-eight test has 510,108. The below-sixteen and exact-short tests
have 639,586 (32.39%) and 636,078 (32.21%). With a hypothetically
aligned block start 10.93% of eight-literal stores would split cache
lines. The actual output address is unknown. Charge the worst observed
fraction over all 64 displacements. No benefit counted for any other
split access.

## Prices before building

[Detailed debits and opportunities](results/f16/prices.json),
[controls](results/f16/base.json), [machine-readable order](results/f16/rank.tsv),
[estimator](batch_prices.py), [independent arithmetic](batch_audit.py)
and [its check](results/f16/audit.txt). Run these after F13 with its SQ_DIR.

* The comparator is FIUW8. Reproduce its full F13 estimate in each
  layout and change the group costs for 4 or 16 using F12, including
  the mix of continuation lengths. The F13 group has eight codes
  of two bytes each. The eight-code destination proof has 128 spare
  bytes. Every group begins at an offset below 65,536. At most seven
  prior shorts and the current 16-byte write consume those spare bytes.
  A LONG head has its own original narrowing. At page end keep the full
  final length, which can equal 65,536.
* Value each eliminated narrowing at at most one issue slot, 0.0683 ns.
  Allow 85% of that amount centrally and pay for an extra narrowing if
  the very first code exits. For a direct literal store the maximum
  recoverable work is the old per-short price minus the existing shared
  loop credit. Never charge that as a benefit twice. Include the test,
  load, constants, pack, output, pointer updates, control flow and
  extra input read on failed probes. Keep all previous allocations,
  speculative seeds, rejected blocks and their recovery costs.
* Outcome changes are counts in tape order with a false state at the
  start of each Program. They are **not** branch misses. Price 0.25,
  0.60 and 1.00 misses per change as scenarios at 3.65 ns per miss.
  The final column uses the high scenario. It is not a hard worst case.
  The [full table](results/f16/rank.tsv) also stresses all removals
  and additions. The price records include the breakpoints.
* The ceiling below is an unattenuated x4 wall upper estimate of free
  removal within the model. It includes a positive change to the
  preexisting group-size price if any. New charges are x1 CPU ms added
  on top of the corresponding group-size baseline. Gains are **incremental** x4 wall milliseconds saved in D and J,
  with the shared composition correction applied to total cost before
  differencing. The unchanged total controls save 0.646 and 0.396 ms.
  The suffix n applies the shared offset proof, u retains every narrow
  instruction. The name describes the extra mechanism where present.

| Design | Change | Ceiling D / J | New charges D / J | Gain D | Gain J | J high misses |
|---|---|---:|---:|---:|---:|---:|
| Repeat-8n | After any complete group, vector test for raw literals | 2.052 / 2.052 | 3.464 / 3.464 | +0.472 | +0.472 | +0.044 |
| Offset-8n | One u16 offset for a whole short group | 0.542 / 0.542 | 0.041 / 0.041 | +0.371 | +0.371 | +0.371 |
| Vector-8n | Exclusive-or and vector bit test on the high bytes | 2.270 / 2.270 | 4.292 / 4.292 | +0.370 | +0.370 | -0.146 |
| Alias-8n | Privatise edited one-byte copies as raw aliases | 2.270 / 2.270 | 4.375 / 4.375 | +0.341 | +0.341 | -0.175 |
| TailVector-8n | Validate a partial group at an exact page tail | 0.729 / 0.729 | 0.403 / 0.403 | +0.315 | +0.315 | +0.293 |
| JumpNext-8n | Use a zero-gap successor bit on the existing CRC action | 0.608 / 0.611 | 0.321 / 0.321 | +0.281 | +0.281 | +0.248 |
| Pair-8n | One proof per pair of stores | 0.305 / 0.305 | 0.041 / 0.041 | +0.202 | +0.202 | +0.202 |
| Vector-8u | Exclusive-or and vector bit test on the high bytes | 2.000 / 2.000 | 4.251 / 4.251 | +0.192 | +0.192 | -0.324 |
| Equal-8n | Byte equality and movemask for literal-only packs | 2.270 / 2.270 | 4.829 / 4.829 | +0.183 | +0.183 | -0.333 |
| View-8n | Prove one output interval for the entire view | 0.591 / 0.591 | 0.755 / 0.755 | +0.157 | +0.157 | +0.157 |
| Offset-4n | One u16 offset for a whole short group | 0.502 / 0.470 | 0.050 / 0.050 | +0.344 | +0.139 | +0.139 |
| First-8n | Vector literal test only at a view entrance | 0.760 / 0.760 | 1.501 / 1.501 | +0.049 | +0.049 | -0.103 |
| Offset-16n | One u16 offset for a whole short group | 0.511 / 0.511 | 0.034 / 0.034 | -0.060 | +0.041 | +0.041 |
| Repeat-16n | After any complete group, vector test for raw literals | 1.180 / 1.180 | 2.045 / 2.045 | -0.186 | -0.086 | -0.350 |
| Cells-8n | Rebase the cell table so raw literals have high byte zero | 0.542 / 0.542 | 1.768 / 1.768 | -0.230 | -0.230 | -0.230 |
| Integer-8n | Two 64-bit literal masks and integer extraction | 2.270 / 2.270 | 6.019 / 6.019 | -0.231 | -0.231 | -0.815 |
| Repeat-4n | After any complete group, vector test for raw literals | 2.909 / 2.876 | 7.012 / 7.012 | -0.031 | -0.236 | -1.190 |
| Split-8n | Gate second half by four literal codes | 2.270 / 2.270 | 6.178 / 6.178 | -0.286 | -0.286 | -1.327 |
| First-4n | Vector literal test only at a view entrance | 0.694 / 0.662 | 1.829 / 1.829 | -0.112 | -0.317 | -0.577 |
| Vector-16n | Exclusive-or and vector bit test on the high bytes | 1.374 / 1.374 | 2.918 / 2.918 | -0.324 | -0.223 | -0.561 |
| First-16n | Vector literal test only at a view entrance | 0.705 / 0.705 | 1.374 / 1.374 | -0.359 | -0.258 | -0.334 |
| Vector-4n | Exclusive-or and vector bit test on the high bytes | 3.100 / 3.068 | 7.873 / 7.873 | -0.167 | -0.372 | -1.474 |
| Below16-8n | One top-bit rejection of width 16 and LONG | 1.617 / 1.617 | 3.696 / 3.696 | -0.452 | -0.462 | -1.237 |
| Vector-4u | Exclusive-or and vector bit test on the high bytes | 2.946 / 2.913 | 7.823 / 7.823 | -0.260 | -0.478 | -1.585 |
| Lead4-8n | Emit four direct literals if the prefix alone matches | 1.645 / 1.645 | 5.219 / 5.219 | -0.483 | -0.500 | -1.233 |
| Vector-16u | Exclusive-or and vector bit test on the high bytes | 1.006 / 1.006 | 2.884 / 2.884 | -0.573 | -0.488 | -0.860 |
| Short-8n | One exact all-short proof | 1.627 / 1.627 | 4.218 / 4.218 | -0.629 | -0.675 | -1.444 |
| Below16-16n | One top-bit rejection of width 16 and LONG | 1.389 / 1.389 | 2.907 / 2.907 | -0.701 | -0.630 | -1.222 |
| Initial-8n | Gate the vector check by the first literal | 2.270 / 2.270 | 7.478 / 7.478 | -0.757 | -0.806 | -2.224 |
| Short-16n | One exact all-short proof | 1.405 / 1.405 | 3.252 / 3.252 | -0.837 | -0.766 | -1.360 |
| Tag-8n | Build a literal bit plane during page construction | 2.270 / 2.270 | 7.785 / 7.785 | -0.884 | -0.933 | -1.551 |
| Runs-8n | Test only after a prior all-literal group | 1.593 / 1.593 | 6.893 / 6.893 | -1.206 | -1.255 | -1.648 |
| Below16-4n | One top-bit rejection of width 16 and LONG | 1.692 / 1.659 | 5.100 / 5.100 | -0.969 | -1.263 | -2.260 |
| Prepared-8n | Do a complete packing pass after sparse returns | 2.270 / 2.270 | 9.356 / 9.356 | -1.538 | -1.587 | -2.205 |
| Short-4n | One exact all-short proof | 1.698 / 1.665 | 5.980 / 5.980 | -1.333 | -1.627 | -2.609 |
| VectorCRC-8n | Feed literal packs straight to the reverse CRC recurrence | 0.819 / 0.817 | 5.600 / 5.634 | -1.709 | -1.772 | -2.390 |
| Scalar-8n | One high-byte gate on each literal position | 2.212 / 2.212 | 15.482 / 15.482 | -4.744 | -4.793 | -8.229 |

## Choice

Build the top three, with the existing 128-byte head, FI seed and
strict u16 gate fixed. Repeat-8n peels the first body and tests
subsequent groups. Offset-8n has no new branch. Vector-8n tests every
group including a possible early exit. The latter two differ by only
0.0006 ms centrally. Treat that as a tie. The three together separate
the offset credit, the new packed store and the price of turning off
the classifier on initial groups. Testing first only, the four-code
and sixteen-code schedules and the extra CRC pathways are stopped
on these terms. Above about 0.887 misses per actual change the
unconditional classifier and offset together are behind F13 even
before code corrections. The repeat-only form has a higher estimated
breakpoint (1.041).

## Reproduce the screen

Use the [F13](MOMENT.md) artifacts. These commands read training only.

```sh
python3 "$p/ordered_groups.py" > "$SQ_DIR/ordered.json"
cmp "$p/results/f15/full.json" "$SQ_DIR/ordered.json"
python3 "$p/batch_prices.py"
python3 "$p/batch_audit.py"
```

## F17 outcome

**Keep Offset only.** The short run starts inside a proved view.
A complete eight-code group of widths 0 through 16 advances by at
most 128 bytes. In a group interrupted by a long code only the
preceding short widths advance the offset. Narrow once at entry,
then add each width directly. The [safe kernel](batch_group.rs)
retains the long escape, small suffix and exact tail. The compiled
full group takes 61 / 63 instructions in D / J, down from 68 / 71
with no extra stack traffic. This is a common decision lifted
from the store loop. It does not depend on guessing the next code.

Here the gains are **estimates** of incremental x4 ms saved vs
FIUW8. The [held prices and decision](results/f17/decision.json)
use every actual exit position from the [independent replay](batch_counts.py).
The common [mixed CRC correction](WINDOWS.md) cancels in these
differences. A negative number means extra cost.

| Candidate | Train paper | Train D / J | Held paper | Held D / J | Held J, adverse branch cost |
|---|---:|---:|---:|---:|---:|
| Offset | +0.371 | +0.362 / +0.362 | +0.359 | +0.350 / +0.350 | +0.350 |
| Vector | +0.370 | +0.102 / −0.029 | +0.341 | +0.080 / −0.047 | −0.629 |
| Repeat | +0.472 | +0.306 / +0.327 | +0.436 | +0.278 / +0.301 | −0.116 |

The prior +0.10 to +0.43 ms held range included the winner. It
missed on the ranking. An all-literal hit costs 13 / 15 instructions
for Vector, 13 / 13 for Repeat. In held the hit rates are 34.59%
and 51.12%. But the failed vector test costs 7 / 8 and 8 / 7
respectively, above the 4–6 forecast. Vector's exit on an initial
small head in J is also one above the eight-slot allowance.
[Code paths](results/f17/routes.json) retain the earlier seed
and insertion costs. Broad stress still reverses the total gain
even on Offset. There is no workstation timing here.

All [three candidates](results/f17/exact.json) match the control
at every block in the [matched feature](results/f17/f17-verify-aot.out)
and [portable](results/f17/f17-verify-portable.out) builds in both
layouts. This includes all seven streams, x4's 1,724 blocks, 452
boundary assignments, 425 mutated inputs, 402 refusals and 198
budget queries. Additional [group checks](batch_edges.rs) cover all
524,288 single substitutions, 19,520 pages across 64 alignments,
the exact observer counts and malformed tapes. In c03 only 11 of
364 Programs qualify. It saves 1.34% of the CRC reads and 0.42% of
the products. The [whole-stream census](results/f17/read.json)
includes speculation on refusals and reports product increases in
c05, c06 and c07. These are limits on transfer across inputs.

```sh
python3 "$p/batch.py" code
python3 "$p/batch.py" verify
python3 "$p/batch.py" verify --portable
python3 "$p/batch_counts.py" --verify
python3 "$p/batch_routes.py"
python3 "$p/batch_screen.py"
```
