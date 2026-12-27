# 0.5.39 §5c worker-count sweep, registered before data

Claim `release-0-5-39`. Candidate `2f3ac8b45dab3e743fa06650f25617b37aac66a8`, base v0.5.38 (`d89d109f5d5f2458df3f8b4fb45db764ed0a9d83`).

`bench/release_inputs.py` classes `src/` as worker-cost inputs, and #4027 and #4111 both change it, so 0.5.38's sweep at `1167b7d6` does not carry over. #4027 is the one that matters here: the streaming reader's workers now build Open's first pass in the front, with 5% to 6% less CPU time from 8 threads up. That changes the workers' cost against the scanner's, which decides the best count.

## Run

`bench-recalibrate-0537-r3`, unchanged, at the candidate, with the design, references, families, rounds, settle and rule of `2026-12-25-recalibration-0537-r3-registration.md`. `src/parallel.rs` is the same file in v0.5.38 and the candidate, so its references are still the shipped trims.

The recipe builds the decoder of the commit it runs at, and its queue row is already on master, so the ready signal names the candidate itself. One attempt. An adoption or a VOID family stops the release for an agent; it is recorded, not re-run.

## What it does not cover

Whole-output `decode_parallel`, where #4111 acts, is not in this sweep: it has no trim. The sweep starts at 4 threads.

## Prediction, recorded before the data

This is a judgement from the earlier runs, not the contention model's output.

- Nothing adopts, and every count keeps its reference.
- Cheaper workers should favour fewer of them. The likeliest exception is therefore one worker less where the scanner sets the pace, from 10 threads up. I expect each such neighbour within 2% of its reference on Wikidata x4, moved towards the smaller count since `1167b7d6`.
- 4/16 at 6 pinned threads stays 3% to 5% faster on Wikidata x4 and is refused again on text or random.
- At 10 pinned threads 7/28 stays slower than the shipped 6/24 on Wikidata x4.
