# 0.5.43 §5c worker-count sweep, registered before data

Claim `release-0-5-43`. Candidate `c83763d5afe365fd4de2025862cad387a7c0258f`, base v0.5.42 (`139e39d32f452fc86df4fcc0b93f2b9b2301da32`).

`bench/release_inputs.py` classes `src/` as worker-cost inputs, and #4258 and #4248 change it, so 0.5.42's sweep at `159cae38` does not carry over. Neither change is in the streaming reader's workers. #4258 acts in the in-memory reader's pool and adds a function to `src/open.rs`. #4248 acts where a reader fills the caller's buffer.

## Run

`bench-recalibrate-0537-r3`, unchanged, at the candidate, with the design, references, families, rounds, settle and rule of `2026-12-25-recalibration-0537-r3-registration.md` and the input check added by `2026-12-27-recalibration-0539-registration.md`. `src/parallel.rs` is the same file in v0.5.42 and the candidate, so its references are still the shipped trims.

The signal names a master commit that carries this registration. Its `src/`, `Cargo.toml` and `Cargo.lock` must be those of the candidate; the holder checks that before signalling. One attempt. An adoption or a VOID family stops the release; it is recorded, not re-run.

If this sweep adopts 4/16 over 5/20 at 6 pinned threads, as 0.5.41's did and 0.5.42's did not, the question goes to Louis with all three sweeps' figures.

## What it does not cover

`BzReader::parallel_in_memory` at two to four threads, where #4258 acts, is not in this sweep. This is a release gate, not a repeat of #4258's qualification.

## Prediction, recorded before the data

This is a judgement from the earlier sweeps, not the contention model's output. The streaming reader's workers run the same source as in 0.5.42, so beyond compiled code layout their costs should be the same.

- Every count but 6 pinned threads keeps its reference.
- 4/16 at 6 pinned threads stays 4% to 7% faster on Wikidata x4 and slower on text, and is more likely refused than adopted.
- 7/28 against 8/32 at 20 unpinned threads stays unresolved.
