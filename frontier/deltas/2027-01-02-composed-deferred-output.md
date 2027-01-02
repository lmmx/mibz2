claim: decoder-composition--composed-deferred-output
by: antigravity
outcome: partial
verdict: vm-go-awaiting-upstream
evidence: branch research/composed-deferred-output at f23deaf2c; [README](../../research/composition-probes/composed-deferred-output/README.md); [review](../../research/composition-probes/composed-deferred-output/REVIEW.md); [SHA-256 parity](../../research/composition-probes/composed-deferred-output/sha256_dump_parity.txt); [vs 0.5.43](../../research/composition-probes/composed-deferred-output/summary_vs_0543.md); [slow](../../research/composition-probes/composed-deferred-output/summary_slow_vs_0543.md); un-queued recipe `bench/cooperative/bench-composed-deferred-i9.json`

# Composing `#4252` and `#4250` in `ComposedStream`

**Naive merge silently disables `#4252` on `ComposedStream`.** Applying `#4250` (`b2053ff8e`) and `#4252` (`d7b9d22d2`) onto `0.5.43` (`1da4e7955`) merges cleanly, yet `src/stream_composed.rs` keeps `Done { bytes: Vec<u8> }` and calls `decode_owned` on all four paths (repair, step 1 fallback, step 1 non-`front_ok` including `Cap::SPARSE`, step 2 fallback), making `DeferredRle` 100% unreachable on eligible `ComposedStream` routes (`threads >= 4`, `phys >= 4`, AVX2+PCLMULQDQ, unlimited quota).

**Compact composition (`f23deaf2c`).** Added `BlockOutput::{expanded_len, into_recyclable_buf}` in `src/lib.rs` and updated `src/stream_composed.rs` (`#![forbid(unsafe_code)]`, 0 new `unsafe`, 0 identity gates) to carry `Done.output: BlockOutput`, charge `ready_bytes` by `mem_bytes()` at publish and all four removal sites, wake on `delivered >= COALESCE_MIN` or charged cap crossing, call `decode_owned_output` with CRC check before delivery, and expand `DeferredRle` directly in `read`/`fill_buf`/`read_to_end`.

**VM screen (4 vCPU, `rustc 1.99.1`, 12 rounds/cell; not physical i9 claims):**
- `T=4 read` vs `0.5.43`: `onebyte` 0.123 [0.113, 0.133] / 10.6 MiB (0.212×); `onebyte-x8` 0.224 [0.181, 0.278] / 20.4 MiB (0.067×); `runs` 0.381; `runs4k` 0.500; `mixed-text-runs` 0.519; `mixed-intrablock` 0.560; retains `#4250` on `wikidata` (0.745 `read`, 0.761 `fill_buf`), `text` (0.775), `pattern` (0.299), and `joined600` (0.581).
- Slow `onebyte-x8` (`64 KiB + 1 ms`): RSS 21.6 (`T=4`), 22.1 (`T=10 sim`), 25.1 MiB (`T=20 sim`) vs 295.2/358.5/329.6 (`0.5.43`) and 279.3/313.4/314.3 (`both-naive`), ~2.5× lower CPU.
- 68 fast cells: vs `pr4250` 34 faster, 1 slower (`joined600 T=1 read` 1.086, untouched `Seq`); vs `pr4252` 32 faster, 2 slower (`T=10 sim` `records`/`text`, both faster than `pr4250`); vs `both-naive` 25 faster, 0 `ComposedStream` regressions.

**Checks & review.** `stream_composed` 11/11, `high_expansion` 5/5, `cpu_identity` 4/4, `clippy` clean; SHA-256 `dump` parity matches `0.5.43` on all 6 checked corpora. Cold review: `APPROVE_WITH_NOTES` (0 `CRITICAL`/`MAJOR`, 4 `MINOR`; `consume` `saturating_add` and `fill_buf` error-replay test fixed). Miri not run (no nightly in VM). Follow-on: `Cap::SPARSE` hits a double `invert_runs` walk in `decode_owned_output` (`src/lib.rs:1200`), still 1.6–2.0× faster than `pr4252` on `onebyte`. Distinct from `#4250` §8 long-stream memory. Recipe prepared, NOT queued while `#4252`/`#4250` and `#4250` `needs_louis` (policy §2d, §8) remain open.

incidents: none
