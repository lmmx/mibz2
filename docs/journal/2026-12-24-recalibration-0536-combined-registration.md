# 0.5.36 §5c worker-count sweep on the combined candidate, registered before data

Claim `release-0-5-36`. Candidate `8cc3954e253cae5d514de5836eddbbcaa769ce29` (#3910 and #3628), base v0.5.35. It replaces `06f2cce2`, retired after its preflight failed.

The sweep at `06f2cce2` adopted nothing (`frontier/deltas/2026-12-24-release-0536-sweep-and-lowt-readback.md`). It does not carry over: #3628 changes `src/placed/contiguous.rs` and `src/placed/contiguous/budget.rs`, which `bench/release_inputs.py` classes as worker-cost inputs. The release chain and Deploy Release both require a sweep whose inputs equal the candidate's.

## Run

`bench-recalibrate-0535-retuned`, unchanged, at the candidate, with the design, references, families, rounds, settle and rule of `2026-12-22-recalibration-0535-retuned-registration.md`. #3628 changes no trim, so the shipped trims it uses as references are still the shipped trims. The recipe and its queue row are already on the candidate, so the ready signal names the candidate itself. One attempt. An adoption or a VOID family stops the release for an agent; it is recorded, not re-run.

## What it does not cover

- **#3910's choice at low thread counts:** the repeat of `bench-par-fused-lowt-i9` at `06f2cce2` passed every admitted placement. It carries over. #3628 changes only `decode_parallel`'s attempt into one contiguous destination, which `BzReader::parallel_in_memory` and the stream decoder never call.
- **#3628's own route:** its registered i9 acceptance (`bench-contiguous-large-output-i9` at 37026838) passed.

## Prediction, recorded before the data

Every family keeps its reference at every count and nothing adopts, as on 22 and 24 December. The stream decoder's source is unchanged; only its addresses move.
