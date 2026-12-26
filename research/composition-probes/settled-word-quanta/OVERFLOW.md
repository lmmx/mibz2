# F29. Keep the physical address after a short class fills

Compare only the two [fixed choices](SPILL-PRICES.md) in
[4bf55f00c](https://github.com/lmmx/mibz2/commit/4bf55f00c0b1ef50f1e88ed27225da9d46bfabf6)
against [Offset](WINDOWS.md). The [overlay](spill_trial.py)
generates safe Rust in disposable trees. No production change.
The [held rates](results/f29/held.tsv) use the training prices.
The expected [per-block totals](results/f29/expected-wikidata.json)
come from old tapes and a separate [placement replay](spill_counts.py).
All times below are model estimates of x4 milliseconds, positive
for less work. There is no elapsed-time measurement here.

## What an unplaced short already owns

A failed class placement has an intact regular slot. A width
below 17 also guarantees that it fits in the 128-byte prefix
used for LONG. Keep that suffix address and use the same
copy. Its true width still advances the pointer. Its zeroed
tail cannot consume a continuation or a CRC jump. Every wide
store must fit inside this block's destination. The exact
ending can use the ordinary width and slot directly.

* **Heads1024** keeps every prior success. When the total
  suffix would require at most 1,024 heads, allow raw
  failures and continue the edit return past full classes.
  Use the limit only for the additional admissions. The
  editor is identical, including all early failures.
* **OmitPair** removes the successful second walk. Aliases
  of the empty string and single bytes already exist, even
  in the ordinary sparse dictionary. Point to them at the
  original edge update. Keep the original edit-attempt
  limit with one decrement per row, the original rollback
  list and dense retry. Only the physically present entries
  receive a head. Other short edits have an ordinary suffix
  slot and a full initialized head.

| Treatment | Split | Active / Programs | Full short stores in fast spelling | Short heads prepared | Fewer CRC read bytes | Fewer products |
|---|---|---:|---:|---:|---:|---:|
| Offset | train | 113 / 117 | 0 | 0 | 44.43% | 41.29% |
| Heads1024 | train | 116 / 117 | 2,740 | 3,356 | 45.00% | 41.84% |
| OmitPair | train | 117 / 117 | 4,578 | 2,069 | 45.38% | 42.20% |
| Offset | held | 106 / 116 | 0 | 0 | 39.36% | 36.01% |
| Heads1024 | held | 116 / 116 | 16,611 | 4,179 | 41.48% | 38.09% |
| OmitPair | held | 116 / 116 | 17,554 | 2,180 | 41.48% | 38.09% |

The short-head column excludes the zero-filled, unused
heads of Offset. A head is initialized per dictionary entry.
A store is executed per fast visit. Denominators include the
whole Program population, including fallback. Held coverage
and admission met the forecast. On the eight other streams
the cap admits 2,807 of 2,930 Programs. Removing the walk
admits all 2,930. That buys 925,298 additional wide short
stores, from 9,149,486 to 10,074,784. Each stream exceeds
100,000 in both arms. Those exposures are a reason to keep
the populations separate.

## Where the increase came from

[Actual binaries](results/f29/arms.jsonl) show the same
page, exact ending and record loops after relocation. All
61 / 63 instructions on full short groups remain. The raw
insert, seed and mixed CRC paths have no additional cost by
the F28 rule. The [producer inspection](spill_lowering.py)
does find additional costs on records that were already in
the suffix. A 128-byte prefix assembled out of a 16-byte
slot and zeros goes through a stack temporary. It writes
144 bytes and reads 128. Each 32-byte reload spans more
than one prior store. Count the actual bytes, with an extra
sensitivity case for one miss-equivalent per such record.
This is a risk scenario, without a hardware stall count.

Recurring preparation costs 14 / 16 extra issue slots per
old hole in D / J, above the forecast 3 through 10. Even
old true LONG slots grow by 4 / 5. The [return loop](spill_capture.py)
also costs more than budgeted. The cap exposes 403 extra
inspections and 325 installations in held. A recurring full
return needs 65 / 71 slots against a budget of 24. Include
all additional setup, entries, exits and changes of earlier
paths. This adds 11,667 / 13,137 slots for capture alone.

OmitPair deletes the full previously charged return. It
already loses in J training [before the editor](results/f29/omitpair-upper.json).
[Stop and slot comparison](results/f29/editor.json) adds
6,642 / 4,701 training and 3,866 / 2,848 held slots beyond
budget. The stop path has a larger entry cost. New normal
short records retain a tag test. The compiler also changed
parts of the hit application and earlier checks. Credit no
improvement in any such part. Leave this an optimistic
budget comparison, ineligible to qualify. Separately, one
LONG import remains unused in the unobserved OmitPair build
because its last use there was the deleted pass.

| Treatment | Split | F28 paper increment D / J | After compiled charges D / J | Higher miss exposure J | Stress total J |
|---|---|---:|---:|---:|---:|
| [Heads1024](results/f29/heads1024-static.json) | train | +0.03281 / +0.02349 | +0.01722 / +0.00603 | +0.00326 | −0.964 |
| Heads1024 | held | +0.06240 / +0.03527 | +0.04267 / +0.01336 | −0.00359 | −1.260 |
| [OmitPair](results/f29/omitpair-static.json) | train | +0.01891 / +0.00686 | +0.00655 / −0.00717 | −0.01436 | −1.008 |
| OmitPair | held | +0.06594 / +0.03877 | +0.05193 / +0.02289 | +0.00273 | −1.251 |

The predicted leader on the weaker training layout remains
first. Its weaker held increment fits the forecast interval
of −0.04 to +0.06. One extra miss-equivalent per temporary
on top of full branch exposure makes that increment −0.01425.
OmitPair stops even though it appears cheaper on held.
Do not reverse the choice or infer throughput from this.

## Exactness conditions

Use [boundary witnesses](spill_limits.rs) for 298 stop and
rollback cases, 12 cap cases and 4,095 versus 4,096 empty
edits. Include refusals after aliases in the presence of
multiple hits and dense retry. Check 2,989 page assignments
with all 17 short widths, exact endings and full groups,
all 452 prior boundaries, the same 425 mutations, every
block of all ten fixtures, the public and ten-worker direct
paths. Verify costs field by field against the predicted
trace including x4 placement offsets. Each D / J observer
must match in AOT and portable builds. [Four checks](results/f29/heads1024-exact.json)
for the cap agree. Each checks 5,681 blocks and 4,095
Programs including x4. A [second calculation](results/f29/f29-audit-first.txt)
checks exactness receipts, every exposure and all four
increments. This meets the static rule. The two lowest
increments, +0.00603 ms training and +0.01336 held, are
too sensitive to justify changing the current i9 submission.
The remaining [four OmitPair checks](results/f29/omitpair-exact.json)
also agree on all blocks, guard and mutation cases.
The [final audit](results/f29/f29-audit.txt) confirms
the static rejection on training J.

```sh
python3 "$p/spill_held.py"
python3 "$p/spill_counts.py"
python3 "$p/spill_trial.py" code > "$SQ_DIR/f29-code.out"
python3 "$p/spill_trial.py" verify
python3 "$p/spill_trial.py" verify --portable
python3 "$p/spill_lowering.py" > "$p/results/f29/routes.json"
python3 "$p/spill_capture.py" --arm Heads1024 OmitPair --receipt
python3 "$p/spill_edit.py"
python3 "$p/spill_counts.py" --verify > "$p/results/f29/exact.json"
python3 "$p/spill_screen.py" > "$p/results/f29/decision.json"
python3 "$p/spill_verify.py"
```
