# 0.5.41 §5c worker-count sweep, registered before data

Claim `release-0-5-41`. Candidate `4e16f51447db5de00dfe1b5d7a854b1b9794f120`, base v0.5.40 (`432979e7f2adf298bd5d4d08e7899fe8c97a7235`).

`bench/release_inputs.py` classes `src/` as worker-cost inputs, and #4171 changes it, so 0.5.40's sweep at `be059091` does not carry over. #4171 builds the first structures of the inverse BWT inside Huffman decoding, in the contiguous decoder that whole-output `decode_parallel` uses. It also touches `src/open.rs` and `src/open/interval_rle.rs`, which are compiled into the streaming reader too.

## Run

`bench-recalibrate-0537-r3`, unchanged, at the candidate, with the design, references, families, rounds, settle and rule of `2026-12-25-recalibration-0537-r3-registration.md` and the input check added by `2026-12-27-recalibration-0539-registration.md`. `src/parallel.rs` is the same file in v0.5.40 and the candidate, so its references are still the shipped trims.

The signal names a master commit that carries this registration. Its `src/`, `Cargo.toml` and `Cargo.lock` must be those of the candidate; the holder checks that before signalling. One attempt. An adoption or a VOID family stops the release; it is recorded, not re-run.

## What it does not cover

Whole-output `decode_parallel`, where the new constructor acts, is not in this sweep: it has no trim. This is a release gate, not a repeat of the qualification of #4171.

## Prediction, recorded before the data

This is a judgement from the earlier sweeps, not the contention model's output. The streaming reader does not call the new constructor, so beyond compiled code layout its costs should be those of 0.5.40.

- Nothing adopts, and every count keeps its reference.
- 4/16 at 6 pinned threads stays 4% to 7% faster on Wikidata x4 and is refused again on text.
- 7/28 against 8/32 at 20 unpinned threads stays unresolved.
