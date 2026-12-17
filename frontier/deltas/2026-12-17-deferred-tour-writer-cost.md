claim: decoder-composition--deferred-tour-writer-cost
by: antigravity
outcome: done
evidence: research/composition-probes/deferred-tour-writer-cost/README.md, research/composition-probes/deferred-tour-writer-cost/PROTOCOL.md, research/composition-probes/deferred-tour-writer-cost/findings.tsv, research/composition-probes/deferred-tour-writer-cost/raw/
verdict: stop

**DECISIVE-STOP on five deferred-tour writer rewrites (`A`, `B`, `C`, `D`, `R`) against unchanged Qbase (`c85b6d2c5c5f`) on Wikidata ×4 (`838,800,784 B`, 932/932 programs accepted, VM `W = 4` and `W = 1`, `default` and `JCC-32B`, `n = 9` interleaved rounds, `/tmp/mibz2-antigravity-1001-heavy.lock`).** Every arm passed full byte-exactness, malformed-input parity, and unit tests (`297/297` on `Q`, `296/296` on `A`–`D` plus alignment/tile-boundary tests; `0` edits to `src/`, `Cargo.*`, queue, or 0.5.33; `0` i9 spend).

- **JCC-32B alignment trap exposed:** In `default` builds, Arms `B` (`spell_codes_until_long` + `copy_long_slice`) and `C` (8 KiB L1 tile + single-pass fused PCLMULQDQ CRC + `_mm_store_si128`) looked `-2.3%` to `-6.5%` faster at `W = 4` (`default-ref-w4`: `B` `0.9353 [0.8974, 0.9748]`, `9/9`; `C` `0.9368 [0.8980, 0.9772]`, `8/9`). Under frozen `JCC-32B`, unchanged `Q` itself sped up `-8.5%` wall / `-8.7%` user CPU (`762.77 -> 698.18 ms`, `2.3973 -> 2.1878 s`) because `default` `Q::spell` had two macro-fused branches crossing 32B boundaries (`0xacffd`, `0xad01d`), and aligned `Q` beat every arm (`jcc-w4` API/CPU: `A` `1.0278/1.0600`, `B` `1.0397/1.0152`, `C` `1.0267/1.0191`, `D` `1.0508/1.0447`).
- **Instruction translation (`A`, `B`, `R`):** Census of all 932 programs (`106.27M` codes) shows `81.56%` are 1-byte literals (`10.33%` of bytes) and `6.43%` (`6.83M`) are `LONG` words carrying `81.29%` of output bytes (mean `99.8 B`). LLVM already auto-vectorizes `Q::spell`'s 16-code unpack; `A`/`B` removed `6.83M` `memcpy` calls and `10.30M` redundant `i == prev` stores at the cost of `5.4x` more dictionary lookups (`106.27M` vs `19.60M`) and 1-byte-stride literal stores. Explicit SSE2 `R` (`if mask == 0`, `if i > prev`) regressed even on `default` (`1.0253/1.0276`) from ~10M high-entropy branch mispredictions.
- **Avoiding CRC read-back (`C`, `D`):** `C` eliminated all `838.8 MB` `dst` read-back for CRC (`69.0 ms`, `0.082 ns/B`) but paid `~99.5 ms` (`0.119 ns/B`) to flush `tile -> dst` (`+31.8 ms` net over `B` on prefaulted finish). Non-temporal `_mm_stream_si128` (`D`) regressed further (`+33.1 ms` compute, `+48–58 ms` `sys_s`, `1.0508 [1.0040, 1.0997]` API) by hitting freshly demand-zero-faulted cache-resident 4 KiB pages.
- **Smallest justified next experiment:** Replace **only** `Q::spell`'s single `LONG` `copy_from_slice` (`6.83M` GLIBC `memcpy` calls for `81.3%` of bytes) with an inline 32B/16B copy while keeping `Q::spell`'s branchless auto-vectorized `low[]`/mask loop untouched, measured under `JCC-32B`.

Utility: 3 | Exposes an 8.5% JCC-32B trap on `Program::spell`, establishes the exact 932-program deferred-tour census, closes tile-buffered CRC fusion and fresh-4 KiB NT stores, and isolates the single surgical LONG-only copy test.

incidents: none
