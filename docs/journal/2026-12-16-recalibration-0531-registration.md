# Worker-count recalibration for the 0.5.31 candidate

The 0.5.31 candidate is master `6c86a9648a02` (the merge of #3528; `src/`, `Cargo.toml` and `Cargo.lock` equal to every later master head that changes only research, bench and frontier files). It contains one default-path change since 0.5.30 (`v0.5.30`, `c7678564e379`, the base for the subsequent §3.5 preflight): at the measured cell, the i9 unpinned from ten requested threads, `decode_parallel` first makes one guarded attempt that decodes straight into one contiguous destination at the requested width (ten, or eight on dense streams), and any refusal falls back to the unchanged route (#3528, the reviewed #3486 candidate; independent B5 review PASS).

Run `bench-recalibrate-0531` from `bench/recalibrate-0531`. The recipe verifies its decoder, Cargo files and `.github/ci_scope.py` against the pin.

## Why the sweep is required

The release adds a candidate scan before decoding at the cell, a different destination and a different worker count from the pool's, so §5c.1's "extra pre-scan even when the final routes are identical" applies. The #3486 physical screen (Wikidata x1 and x4, 4, 10 and 20 threads, bundle ea0ef372) measured this change against production at those widths; it is a screen of the guarded choice, not the worker-count sweep.

## Frozen design

The 0.5.30 design is reused unchanged (`2026-12-15-recalibration-0530-registration.md`, and through it the 0.5.29 and earlier designs): pinned grid 4, 6, 8, 10; unpinned grid 4, 6, 8, 10, 12, 16, 20; Wikidata x4, text and random; twelve paired rounds; the same placements, settles, guards and memory gate; each placement one Holm family at alpha 0.025; and the in-memory dispatch family scored by `bench/two_arm.py`. The public `mibz2-whole` arm takes the direct route at the unpinned cells from ten threads, so its comparison against the shipped trims is the sweep of the guarded choice. Only the recipe name, output directory and decoder pin change. `tests/recalibrate_arms.rs` is carried unchanged.

Nothing about the rule moves: an ADOPT is recorded (C2) and needs its C6 review and then the §3.5 preflight on the retuned pin; a VOID family is repaired under the existing rule. The objective metric remains the fully paid complete `decode_parallel` return on Wikidata x4; other corpora are guards.

## Prediction, recorded before the data

The unpinned cells from ten threads already run the direct route at its measured width; below ten and every pinned cell are unchanged routes with unchanged worker cost, so those references should not move. The likeliest finding is no adoption in any family. No MONODROMY contention-model prediction is computed (§5c.3); that is recorded as not run, not as agreement.
