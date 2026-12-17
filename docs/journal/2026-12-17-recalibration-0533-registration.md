# Worker-count recalibration for the 0.5.33 candidate

The 0.5.33 candidate is the master commit that merges #3612 (`PENDING`; `src/`, `Cargo.toml` and `Cargo.lock` equal to every later master head that changes only research, bench and frontier files). The base for the subsequent §3.5 preflight is `v0.5.32` (`5d90372e61ac`). It contains one default-path change since 0.5.32: the deferred interval tour of the research Qbase arm on the direct contiguous route. While the Open endpoints are wired, interval metadata locates the RLE1 count bytes, the dictionary is edited so the post-RLE1 length is exact, the planner publishes it early, and the worker later spells the recorded page tape into the destination slice with the 32 KiB tile CRC. Every refusal reconstructs from the untouched run records and takes the 0.5.32 route. The reviewed head and its independent B5 and scientific reviews are recorded on #3612; the whole-output screen and the integrated comparison against 0.5.32 are the cost evidence (`PENDING` readbacks).

Run `bench-recalibrate-0533` from `bench/recalibrate-0533`. The recipe verifies its decoder, Cargo files and `.github/ci_scope.py` against the pin; both the pin and the input digest are `PENDING` until the candidate is merged and are then set in a queue-only change before the row is queued.

## Why the sweep is required

The release changes what a worker costs: output-stage work per block (a deferred tape spelled later, with the CRC folded into tile settlement) and the CPU per output byte, so §5c.1's first trigger applies even though admission is unchanged. The integrated comparison measures the candidate at the shipped trim; it is not the worker-count sweep.

## Frozen design

The 0.5.32 design is reused unchanged (`2026-12-16-recalibration-0532-registration.md`, and through it the earlier designs): pinned grid 4, 6, 8, 10; unpinned grid 4, 6, 8, 10, 12, 16, 20; Wikidata x4, text and random; twelve paired rounds; the same placements, settles, guards and memory gate; each placement one Holm family at alpha 0.025; the in-memory dispatch family scored by `bench/two_arm.py --primary-rule 2026-12-14`. Only the recipe name, output directory and decoder pin change. `tests/recalibrate_arms.rs` is carried unchanged.

An ADOPT is recorded (C2) and needs its C6 review and then the §3.5 preflight on the retuned pin; a VOID family is repaired under the existing rule. The objective metric remains the fully paid complete `decode_parallel` return on Wikidata x4; other corpora are guards.

## Prediction, recorded before the data

The staged cost change is about 8% less CPU per output byte at unchanged memory traffic and admission, so the best counts should not move. The likeliest finding is no adoption in any family. No MONODROMY contention-model prediction is computed (§5c.3); that is recorded as not run, not as agreement.
