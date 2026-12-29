# 0.5.37 §5c worker-count sweep, registered before data

Claim `release-0-5-37`. Candidate `fbc959009975b558292b758d7c287ce168fe9512` (#4028's merge), base v0.5.36.

#4028 changes `src/parallel.rs`, which `bench/release_inputs.py` classes as a worker-cost input, so the 0.5.36 sweep at `8cc3954e` does not carry over. The release chain and Deploy Release both require a sweep whose inputs equal the candidate's.

## Run

`bench-recalibrate-0535-retuned`, unchanged, at the candidate, with the design, references, families, rounds, settle and rule of `2026-12-22-recalibration-0535-retuned-registration.md`. #4028 changes no trim, so the shipped trims it uses as references are still the shipped trims. The recipe and its queue row are already on the candidate, so the ready signal names the candidate itself. One attempt. An adoption or a VOID family stops the release for an agent; it is recorded, not re-run.

## What it does not cover

The sweep starts at 4 threads. #4028's own cells, 2 and 3 threads, were measured by `bench-low-thread-worker-only-i9` at `79c7d558` on the same `src/` (PASS, evidence 416fcbff). That run compares kernels at the full worker count. It does not try fewer workers at 2 or 3 threads, and neither does this one.

## Prediction, recorded before the data

Every family keeps its reference at every count and nothing adopts, as at `8cc3954e`. No kernel, trim or window changes, and every arm in the sweep names its worker count and kernel except the two whole-output dispatch arms, which #4028 does not reach.
