# 0.5.38 §5c worker-count sweep, registered before data

Claim `release-0-5-38`. The candidate is the merge commit of #4025, which has not landed when this is written; base v0.5.37 (`726072171020517853f96e9714f7ac6af80faf56`).

`bench/release_inputs.py` classes `src/` as worker-cost inputs, and #3992, #3940 and #4025 all change it, so 0.5.37's sweep at `24c75b11` does not carry over. #4025 also changes the scanner's cost against the workers', which is what decides the best worker count at 8 threads and more.

## Run

`bench-recalibrate-0537-r3`, unchanged, at the candidate, with the design, references, families, rounds, settle and rule of `2026-12-25-recalibration-0537-r3-registration.md`. None of the three changes a trim, so its references are still the shipped trims. If #4025's merge does change one, this registration is void and a new one is written before any data.

The recipe builds the decoder of the commit it runs at, and its queue row is already on master, so the ready signal names the candidate itself. One attempt. An adoption or a VOID family stops the release for an agent; it is recorded, not re-run.

## What it does not cover

Whole-output `decode_parallel`, where #3940 and most of #3992 act, is not in this sweep: it has no trim. The dispatch family times the in-memory reader against the streaming path over the same bytes. The sweep starts at 4 threads.

## Prediction, recorded before the data

This is a judgement from the earlier runs, not the contention model's output.

- Nothing adopts, and every count keeps its reference.
- The likeliest exception is one more worker where the scanner sets the time: 7/28 at 10 threads, pinned or not, and 8/32 at 12 unpinned. A cheaper scanner can feed another worker. On Wikidata x4 I expect each within 2% of its reference, moved towards the larger count since `24c75b11`. On text the larger count should still lose, by 4% to 15%, which refuses the adoption.
- 4/16 at 6 pinned threads stays faster on Wikidata x4 and is refused again on text or random.
- In the dispatch family the streaming arm (`mibz2-mem`) gains on the in-memory one from 10 threads, by less than #4025's 4% to 7% over a file, and does not overtake it.
