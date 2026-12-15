# Worker-count recalibration for the 0.5.29 candidate

The 0.5.29 candidate is master `dc53aebfd981` (same `src/`, `Cargo.toml`, `Cargo.lock` and `.github/ci_scope.py` as the merge of #3405, `1bf62b23`). It contains two default-path changes since 0.5.28 (`v0.5.28`, `233673b9a921`, the base for the subsequent §3.5 preflight):
- the u8 symbol handover between scanner and workers, #3399 (`bb1324b8`; frozen i9 C6 ADOPT, independent B5 review PASS in #3421);
- Python `decompress()`'s multi-copier handover fill, #3405 (`1bf62b23`; Python-only).

Run `bench-recalibrate-0529` from `bench/recalibrate-0529`. The recipe verifies its decoder, Cargo files and `.github/ci_scope.py` against the pin, and refuses to run on any other `src/`.

## Why the sweep is required

`release_preflight.py classify_paths` over `v0.5.28..dc53aebf` returns `requires_recalibration = true` and `requires_i9_gate = true`: `src/block.rs`, `src/bwt.rs`, `src/huff.rs`, `src/mtf.rs`, `src/open.rs`, `src/parallel.rs`, `src/read.rs`, `src/runs.rs` and `src/runs/fold.rs` are worker-cost paths. #3399 changes the bytes per symbol that workers consume, so RELEASING §5c.1 ("DRAM bytes per output byte", "work per block") applies; its own adoption panels judged adoption, not the trims.

## Frozen design

The 0.5.26 design is reused unchanged (`2026-12-14-recalibration-0526-registration.md`, and through it the 0.5.25 and 0.5.24 designs): the pinned grid 4, 6, 8, 10 and the unpinned grid 4, 6, 8, 10, 12, 16, 20; Wikidata ×4, text and random; twelve paired rounds; the same placements, settles, guards and memory gate; each placement one Holm family at α 0.025, and the dispatch family (`mibz2-dp-pool-from-10` against `mibz2-dp-stream`, unpinned at 10, 12, 16, 20) scored by `bench/two_arm.py` at the recipe's commit. Only the recipe name, output directory and decoder pin change. `tests/recalibrate_arms.rs` is carried from the 0.5.26 branch and asserts that every shipped reference is still the arm the default builds.

Nothing else about the rule moves: an ADOPT is recorded (C2) and needs its C6 review and then the §3.5 preflight on the retuned pin; a stream-family or dispatch-family loss follows the 0.5.26 consequences; a VOID family is repaired under the existing rule.

## Prediction, recorded before the data

The u8 handover moves one byte per symbol instead of a wider word, so per-block worker traffic falls and the contention knee, if it moves, moves toward more workers. The 0.5.28 adoption panels showed Wikidata 10T 0.962 and no primary loss, with guard losses under 1.2% at pattern 1T, 8T and 12T and runs 8T. So every shipped reference should stay; the most likely cell to adopt is a larger unpinned worker count on Wikidata (12 against the shipped count). No MONODROMY contention-model prediction is computed (§5c.3). That is recorded as not run, not as agreement.

Record the physical bundle digest, run commit, decoder pin and every family's verdict. Publication stays blocked until `bench/release_preflight.py verify` passes on exact-pin evidence.
