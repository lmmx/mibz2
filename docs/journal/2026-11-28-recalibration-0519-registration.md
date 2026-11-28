# Pre-release §5c worker-count recalibration for v0.5.19 (frozen registration)

**Pinned decoder:** `00df0ba354785d6e98d492ccd14c95fe338588a6` (`origin/master`, post-`v0.5.18` `edf2ceafc292afba4312a8d38115b06cd676ba54`)
**Recipe:** `just bench-recalibrate-0519` on branch `bench/recalibrate-0519` (zero changes to `src/`, `Cargo.toml` or `Cargo.lock` relative to `00df0ba3`; the recipe checks it with `git diff --quiet`)
**Policy:** `docs/RELEASING.md` §3.4, §5c and §5.4; `docs/team/PERFORMANCE-POLICY.md` §2
**Design:** identical to `docs/journal/2026-11-28-recalibration-0518-registration.md` §3 (same arms, counts, corpora, rounds, settles, Holm families and α), re-pinned. One mechanical change: the two `two_arm.py` calls carry their shared flags inline rather than through a bash array, so `bench/test_two_arm.py`'s invocation check can parse them (161/161). The flags and their values are unchanged.

## 1. Why §5c applies to v0.5.19

`bench/release_preflight.py classify_paths` over `v0.5.18..00df0ba3` flags `src/read.rs` in `WORKER_COST_EXACT`, so `requires_recalibration = true`, and the gate accepts only a `completed` recalibration. The changes since `v0.5.18`:

- `#1397` (`318c870b`, `src/python.rs`, `python/mibz2/`): Python text mode, streaming `BZ2Decompressor`, `Reader::read1`. Python delivery only; the Rust decoder and its workers are untouched.
- `#1398` (`b4135e21`, `src/read.rs`): `BzReader::read_to_end` / `read_to_string` overrides for `Seq` and `Par`, the `BufRead::fill_buf` no-refill fast path, and `ReadSource::view`'s first chunk allocated by `vec![0; CHUNK]` (allocator-zeroed pages) in place of `resize`.

None of these changes the kernel's admission, its work per block, its scratch or its window. `src/parallel.rs` (the trims) is byte-identical to `v0.5.18`. The `ab` arms drain through `Read::read` into a 4 MiB buffer (`examples/ab.rs` `drain`), so the new `read_to_end` paths are not on the measured path. The `ReadSource` first-chunk change touches the scanner's input buffer once a decode. §3.4 says "when uncertain, require it", and the gate is mechanical, so the sweep runs.

## 2. Traffic-model prediction (§5c.3, frozen before data)

Under MONODROMY's contention model (records 45–55; scanner and workers co-limit at the eight-worker knee, `frontier/DECODER.md`), neither station's per-block cost nor its DRAM bytes per output byte moves. So neither the crossover nor any count's best trim should move.

- **Pinned 10, 8, 6, 4:** shipped `7/28`, `6/24`, `5/20` and eager `3/12` hold, as in the 0.5.18 sweep (`f8b21e4c`).
- **Unpinned 8–20:** shipped lazy `8/32` holds. `9/36`, `9/27` and `10/40..10/80` do not beat it.
- **Unpinned 6, 4:** shipped lazy `6/24` and `4/16` hold.
- The 0.5.18 sweep's one finding, pinned 10 `8/32` (−8.9% Wikidata, +6.4% text, NOT ADOPTED), is predicted to recur in the same form: a split verdict, not an adoption.

## 3. Decision rule (unchanged from 0.5.18 §3)

- `NOT ADOPTED` (or `A FINDING, NOT ADOPTED`) in both families: the trims stay. Record `preflight_recalibration = completed` at commit `00df0ba3` with this bundle's evidence commit and SHA-256 in the `v0.5.19` receipt, and the verdict in `CHANGELOG.md` (§5c.4).
- Any `ADOPTS` cell (Holm α 0.025, no primary or guard loss, no RSS violation): the retune of `src/parallel.rs` is a separate C6 trim PR, and `bench-release-preflight` is re-run on the resulting candidate before `v0.5.19` publishes.
- A VOID family is not a pass. Repair the cause and re-run that family under this same rule.
- **Diagnostic (decides nothing):** system-wide IMC DRAM counters when `kernel.perf_event_paranoid <= 0`.
