# 0.5.36 §5c worker-count sweep, registered before data

Claim `release-0-5-36`. Candidate `06f2cce2d3761bfaf1ba151aa2fd870a1956e42b` (#3910), base v0.5.35.

#3910 changes which decoder `BzReader::parallel_in_memory` picks at low thread counts. It changes no kernel, no worker's work per block and no trim. It does change `src/parallel.rs`, a worker-cost path, so the release chain and Deploy Release both require a sweep measured on the candidate.

## Run

`bench-recalibrate-0535-retuned`, unchanged, at the candidate. Its design, references, families, rounds, settle and rule are those of `2026-12-22-recalibration-0535-retuned-registration.md`: the shipped trims it uses as references are still the shipped trims. The recipe takes its decoder from the checkout, so its name and queue row still say 0.5.35 while `commit.txt` and `pin.txt` name the candidate. One attempt. An adoption or a VOID family stops the release for an agent; it is recorded, not re-run.

## What it does not cover

Its dispatch family compares the pool with the stream decoder at 10, 12, 16 and 20 unpinned threads only. §5c asks for the forced alternatives of a guarded choice, and the choice this release changes is at 1 to 5 pinned threads and 2 and 3 unpinned. The repeat of `bench-par-fused-lowt-i9` on the 0.5.35 kernels compares exactly those (claim `par-fused-lowt-0535-queue`; 5 pinned threads stays interpolated). It is registered in `research/composition-probes/par-fused-lowt/README.md` section 6 and needs its own independent review before it is queued. It is read before the release chain is armed.

If an admitted placement fails the repeat's frozen rule, the release stops and that placement returns to the stream decoder.

## Prediction, recorded before the data

Every family keeps its reference at every count, as on 22 December: the decoders this sweep times are the same code. Nothing adopts.
