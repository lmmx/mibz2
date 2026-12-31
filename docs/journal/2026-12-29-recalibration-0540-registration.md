# 0.5.40 §5c worker-count sweep, registered before data

Claim `release-0-5-40`. Candidate `80350326291c860a5082c145cd789277a037312d`, base v0.5.39 (`5678c94bf682455c91e78ab06d4fd605a5ea2119`).

`bench/release_inputs.py` classes `src/` as worker-cost inputs, and #4163 changes it, so 0.5.39's sweep at `f9908346` does not carry over. #4163 shares one pool of 2 KiB frames in the contiguous decoder, which whole-output `decode_parallel` uses. It also touches `src/open.rs` and `src/runs/ranks.rs`, which the streaming reader's workers share.

## Run

`bench-recalibrate-0537-r3`, unchanged, at the candidate, with the design, references, families, rounds, settle and rule of `2026-12-25-recalibration-0537-r3-registration.md` and the input check added by `2026-12-27-recalibration-0539-registration.md`. `src/parallel.rs` is the same file in v0.5.39 and the candidate, so its references are still the shipped trims.

The signal names a master commit that carries this registration. Its `src/`, `Cargo.toml` and `Cargo.lock` must be those of the candidate; the holder checks that before signalling. One attempt. An adoption or a VOID family stops the release; it is recorded, not re-run.

## What it does not cover

Whole-output `decode_parallel`, where the frames act, is not in this sweep: it has no trim. This is a release gate, not a repeat of the FRAMES qualification.

## Prediction, recorded before the data

This is a judgement from the earlier sweeps, not the contention model's output. The streaming reader does not use the pool. The queue code it shares is now generic over its storage, so beyond compiled code layout its costs should be those of 0.5.39.

- Nothing adopts, and every count keeps its reference.
- 4/16 at 6 pinned threads stays 3% to 6% faster on Wikidata x4 and is refused again on text.
- 7/28 against 8/32 at 20 unpinned threads, 0.9579 at `f9908346` and not established, moves back towards 1.
