# Verify: route STOP W1 (w-feed-w-composition), lens COMPOSITION FACTOR AND HELD-OUT

**Status: IN PROGRESS.** Independent adversarial verifier, internal worker of `explore--paid-inversion-climb`.
Build-free (Python 3 + numpy on recorded evidence only). Nothing compiled, no corpus rebuilt, no timing run.

## Claim under test

W1 (synth/C/w-feed-w-composition.md, witness synth/C/scripts/w_composition.py): 10 GB/s (83.9 ms) for fresh
`decode_parallel` on Wikidata x4 at ten workers on `10t_direct` is not reachable at realistic prices. Its composition
step divides the requirement (126.1-135.0 ms x1) by a composition factor c in {1.051, 0.836, 0.669}, says the best
measured c is 1.051, that every-family-at-ceiling needs c >= 1.04-1.11, and that held-out blocks (1.31-1.38x the
work a byte) are unreachable at c <= 0.836 and reachable at c = 1.051 only with every ceiling.

## Work in progress

- collecting every recorded multi-body stack measurement (route, arms measured, registered/priced, stack);
- recomputing c three ways (against registered, against priced/model, against individually measured arms);
- recomputing the held-out arithmetic.
