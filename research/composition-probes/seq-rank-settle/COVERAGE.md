# Check coverage on the final consumer

The earlier diagnostic counted the factorial X arm. The lazy path now sets
the route bit in the reader and the matched binary chooses the finish at
runtime. Verify that the original counts still describe the survivor and
that the shared producer builds the same ranks under both finishes.
No more wall comparisons or changes to the implementation.

Use separately instrumented builds, never used for time. Print one event
per decoded block, bitmap entry, queue entry, successful front, successful
consumer (and final length), and stock fallback. Check that each block
ends in one consumer or one complete replay. On all eight timed files the
prediction for the lazy reader is the original X counts (scale-16 guards).
This includes one late refusal on text, zero queues on the five secondary
guards and 18 late refusals on distinct. On x1 and distinct, predict the same
producer counts on both matched arms. Any consumer shortfall relative to
the plain finish is part of the cost of settlement. Report it separately.

```sh
python3 "$d/audit.py" "$work/lazy-audit" "$work/data" --lazy
python3 "$d/audit.py" "$work/matched-audit" "$work/data" --matched 0 wikidata distinct
python3 "$d/audit.py" "$work/matched-audit" "$work/data" --matched 3 --reuse wikidata distinct
```
