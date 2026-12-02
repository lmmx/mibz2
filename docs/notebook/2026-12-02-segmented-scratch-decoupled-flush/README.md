# Decoupled flush for the Segmented scratch arena: investigation record

Claim `segmented-scratch-decoupled-flush-rescue` (held by claude-code, session `0e39e2c16f2b`). Append-only.

## Frozen before data (2 December 2026, 15:55Z)

**Question.** Does decoupling `room_segments`'s pass length from `SEG_CHUNK` (full `TILE = 256` tiles, a flush splitting across at most one chunk boundary, successor chunks allocated lazily) remove #1819's `pattern/1` instruction tax while keeping its arena?

**Arms** (same rustc 1.99.1, `--release`, each its own `examples/ab` build):
- `base`: master `7c0d90677850e6976b6d1b780d4c73ab30f70134`.
- `coupled`: master plus `git diff a176654b 0e422376 -- src` (#1819's candidate, unmodified).
- `decoupled`: `coupled` plus the decoupled flush in `src/bwt.rs::room_segments` only (`src/coop.rs`'s room walk unchanged).

**Inputs.** `ab gen` corpora at its default scale on this 4-vCPU VM; SHA-256 recorded with the raw runs.

**Measurement.** `ab run --arms mibz2,mibz2@coupled,mibz2@base` (decoupled is the in-process arm), threads 1 and 4, 12 rounds, `--machine-state` where the counters read. Paired per-round ratios decoupled/base and coupled/base; geometric mean with a 95% bootstrap/t interval as `ab`'s report gives.

**Decision rule (stop_test clause 1, VM part).** Clause 1 passes on this VM only if all of: exact output on every run (ab's hash check) and the safety list (fmt, clippy on default/`trace`/`forward-anchor-lanes`/`walk-stats`, full `cargo test`, Miri on the bwt/coop Miri tests, net `<= 0` unsafe lines vs master); `pattern/1` decoupled/base wall point estimate `<= 1.03`; retired-instruction ratio `<= 1.03` where counters read (recorded as unavailable otherwise). If it passes, the next step is a C6 i9 registration with one independent review; if `pattern/1` wall is above 1.03, record a scoped VM STOP for this variant. The coupled arm is a diagnostic reference only, and other cells are recorded, not judged here.

**Budget.** At most two local variants (this one and, only if allocation/assembly cost is measured to remain, one `SEG_CHUNK` size change), at most 90 minutes of VM bench time.

## Variant 1 result (decoupled flush, closure as written), 2 December 2026 ~16:25Z

Raw: `runs.jsonl` (432 runs, all `same bytes`), `summary.txt` (`ab summary --ref` base), `inputs.sha256`, `callgrind_ir.txt`. The VM has no hardware PMU (`instructions_why`: no such event), so retired instructions were taken as callgrind `Ir` on `ab child mibz2 1 FILE` (single thread, deterministic), one run per arm and corpus.

| cell | decoupled/base wall [95%] | coupled/base wall [95%] | decoupled/base RSS | Ir decoupled/base | Ir coupled/base |
|---|---|---|---|---|---|
| pattern/1 | 0.940 [0.853, 1.035] | 0.985 [0.841, 1.154] | 0.878 | **1.0484** | 1.2135 |
| text/1 | 1.022 [0.932, 1.121] | 1.109 [1.012, 1.215] | 0.841 | 1.0207 | 1.0973 |
| records/1 | 0.990 [0.939, 1.043] | 1.024 [0.968, 1.083] | 0.857 | 1.0052 | 1.0241 |
| random/1 | 0.974 [0.918, 1.034] | 0.983 [0.912, 1.059] | 0.863 | 1.0061 | 1.0273 |
| text/4 | 0.912 [0.859, 0.967] | 0.973 [0.909, 1.040] | 0.905 | - | - |
| pattern/4 | 0.906 [0.827, 0.993] | 0.923 [0.818, 1.040] | 0.870 | - | - |

Other cells (`runs`, `onebyte`, `records/4`, `random/4`) are within noise of 1 on wall with RSS 0.89-0.99; see `summary.txt`.

**Verdict for variant 1 (frozen rule):** wall clause passes (`pattern/1` 0.940 <= 1.03), exactness passes, **instruction clause fails** (`pattern/1` Ir 1.0484 > 1.03). The decoupling recovers 78% of #1819's extra `pattern` instructions (+115.2M -> +26.1M) and reproduces #1819's i9 instruction ratio (1.2135 here vs 1.2193 on the i9), so the replay's structural account is confirmed on the real code.

Where the remaining +26.1M goes (callgrind function self-cost, decoupled minus base): the `flush` closure is emitted out of line (`room_segments::{closure#3}`, 7.08M + 2.02M); new slice bounds checks 5.15M; `room_segments` self +2.9M, loop control -2.3M; chunk-chain assembly `assemble_reversed_with` 2.17M plus `reverse_copy_avx2` +2.1M; `memset` 2.05M.

## Amendment before variant 2 data (prospective; decision rule unchanged)

The frozen budget named only a `SEG_CHUNK` change as a second variant. The measured remainder is mostly code generation (out-of-line flush, bounds checks), not allocation, so the budget is amended before any further data: **variant 2** = variant 1 with the split flush forced inline (`#[inline(always)]` free function, single bounds-checked copy on the no-split fast path), `SEG_CHUNK = 512` unchanged; **variant 3**, only if variant 2's `pattern/1` Ir stays above 1.03 with assembly/allocation still >= 1% of base, = variant 2 with `SEG_CHUNK = 1024`. Same arms, inputs, callgrind measurement and `ab run` protocol; same clause-1 rule; at most 90 minutes total VM bench time. No new unsafe code.

## Variant 2 result (split flush as an inline free function, cold spill)

Callgrind Ir v2/base: pattern 565,709,192 / 539,370,228 = **1.0488**; text 1.0209; records 1.0052; random 1.0061. No change from variant 1: out-of-line emission was not the cost. Inclusive profile on `pattern`: `room_segments` +21.8M over base, of which `flush_spill` (one per chunk crossing, with `alloc_chunk`) 7.0M; chunk-chain assembly `assemble_reversed_with` +4.7M and `reverse_copy_avx2` +2.0M; bounds checks 5.3M. Allocation plus assembly is about 13.7M (2.5% of base), above the amendment's 1% condition, so variant 3 (`SEG_CHUNK = 1024`) runs. Clause-1 instruction verdict for variant 2: fail (1.0488 > 1.03). Not timed with `ab run` (its Ir equals variant 1's).

## Variant 3 result (variant 2 with `SEG_CHUNK = 1024`)

Callgrind Ir v3/base: pattern 560,698,772 / 539,370,228 = **1.0395**; text 1.0168; records 1.0042; random 1.0050. Informational timing (`runs-v3.jsonl`, `summary-v3.txt`; recorded, not judged): pattern/1 wall 1.043 [0.913, 1.193], text/4 0.860 [0.803, 0.921]; RSS/base text/1 0.856, text/4 0.923, pattern/1 0.897, pattern/4 0.862 (the 512-byte arena gave text/1 0.841). VM wall intervals are +/-10-12% here, which is why the instruction clause carries the 1T decision.

## Verdict (frozen rule): STOP for variants 1-3 at the VM clause

Clause 1 needs `pattern/1` retired instructions <= 1.03 where counters read. Exact callgrind counts give 1.0484 (v1), 1.0488 (v2), 1.0395 (v3). All fail; the variant budget is spent, so no i9 registration is frozen or queued from this record. Exactness passed on every timed run (432 + 96, `same bytes`) and the bwt unit tests (15/15, with a new chain-shape check: exactly ceil(len/SEG_CHUNK) chunks, all in the arena, ending at the recorded tail).

What it established, for the next taker and for the §2a route:
- The coupled pass truncation is the main cause of #1819's tax, confirmed on real code: #1819 retires 1.2135x master's instructions on `pattern` here (1.2193 on the i9), and decoupling removes about 78% of the excess (v1), 82% with 1024-byte chunks (v3), at the same or nearly the same RSS gain.
- What remains is chunk-boundary work, not pass control: one `flush_spill` with `alloc_chunk` per chunk crossing, and chunk-granular reversed assembly (`assemble_reversed_with`, `reverse_copy_avx2`), plus slice bounds checks. Doubling the chunk cut the remainder by about a fifth (+26.1M -> +21.3M), not to zero.
- `src/coop.rs`'s cooperative room walk still truncates passes at chunk room; it was not changed (that would be new unsafe code under B5).

Not run: Miri (no nightly toolchain installed in this container; the variants add no unsafe code, and the walk's unchanged unsafe tile writes do not depend on chunk size). Clippy and the full test suite results are appended below when they finish.

## Checks on the preserved candidate (v3 tree)

`cargo fmt --check` clean; `cargo clippy --all-targets -- -D warnings` exit 0 under default, `trace`, `forward-anchor-lanes` and `walk-stats`; full `cargo test --release`: 222 passed, 1 failed at first: `bwt::tests::miri_room_walk_handoffs` "never reached: a buffer grown", a coverage assertion. Its deterministic cycle was hard-coded at 1500 rows, shorter than two 1024-byte chunks. The cycle is now `3 * SEG_CHUNK - 36` rows (still 1500 at 512 bytes), and the test passes at both sizes. Net `unsafe` occurrences against master: `src/bwt.rs` 62 -> 39, `src/coop.rs` 46 -> 43 (from #1819's diff; the decoupled flush adds none). Miri not run (see above).

Pins: branch `build/segmented-scratch-decoupled-flush`. The first commit holds #1819's source diff on master plus the decoupled flush (variant 2's code, `SEG_CHUNK = 512`); the second sets `SEG_CHUNK = 1024` (variant 3). Variant 1 differs from variant 2 only in emitting the split flush as a closure; its Ir was within 0.05% of variant 2's, and it is not separately pinned.
