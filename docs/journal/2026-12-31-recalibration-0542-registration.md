# 0.5.42 §5c worker-count sweep, registered before data

Claim `release-0-5-42`. Candidate `970c8c7c5d572916c24299b230d36b170ace6c0e`, base v0.5.41 (`e29814536da3d462767b2eb2032c88b2379842aa`).

`bench/release_inputs.py` classes `src/` as worker-cost inputs, and #4187 changes it, so 0.5.41's sweep at `61e7ae9c` does not carry over. #4187 acts in the contiguous decoder that whole-output `decode_parallel` uses. It also touches `src/open.rs` and `src/open/out_tail_tour.rs`, which are compiled into the streaming reader too.

## Run

`bench-recalibrate-0537-r3`, unchanged, at the candidate, with the design, references, families, rounds, settle and rule of `2026-12-25-recalibration-0537-r3-registration.md` and the input check added by `2026-12-27-recalibration-0539-registration.md`. `src/parallel.rs` is the same file in v0.5.41 and the candidate, so its references are still the shipped trims.

The signal names a master commit that carries this registration. Its `src/`, `Cargo.toml` and `Cargo.lock` must be those of the candidate; the holder checks that before signalling. One attempt. An adoption or a VOID family stops the release; it is recorded, not re-run.

0.5.41's sweep adopted 4/16 over 5/20 at 6 pinned threads, and Louis deferred that retune from 0.5.41 only. If this sweep adopts it again, the question goes back to Louis with both sweeps' figures.

## What it does not cover

Whole-output `decode_parallel`, where #4187 acts, is not in this sweep: it has no trim. This is a release gate, not a repeat of the qualification of #4187.

## Prediction, recorded before the data

This is a judgement from the earlier sweeps, not the contention model's output. Under Callgrind the streaming reader runs the same number of instructions on `text` before and after #4187, to within 0.001% at one thread and 0.1% at two. So beyond compiled code layout its costs should be those of 0.5.41.

- Every count but 6 pinned threads keeps its reference.
- 4/16 at 6 pinned threads stays 4% to 7% faster on Wikidata x4 and slower on text. Its pooled text loss is outside the policy's envelope, so it is more likely to be refused than adopted, but a single sweep can fall either way.
- 7/28 against 8/32 at 20 unpinned threads stays unresolved.
