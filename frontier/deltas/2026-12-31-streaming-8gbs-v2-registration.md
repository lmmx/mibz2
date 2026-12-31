claim: explore--streaming-8gbs
by: antigravity
outcome: partial
evidence: research/composition-probes/streaming-8gbs/{RESULTS.md,HANDOFF.md,patches/streaming-8gbs-v2.patch,i9-v2/}, bench/cooperative/bench-streaming-8gbs-v2-i9.json, base 6cc803495 (v0.5.42 master), candidate 84c06c7bc

# StreamPool v2 registered for decisive physical i9 qualification (`bench-streaming-8gbs-v2-i9`)

Following the preserved attempt 1 `LOSS` (`bench-streaming-8gbs-i9`, `7cd5ba61c667`, `954.03 s` spent of `3,000 s`; readback merged in PR #4218), paired `Read` vs `fill_buf` diagnostics isolated all five root causes (`EOS` `at_block` `rep=11/47`, pre-`perhaps()` `ROOM`/`strips` allocation, `FallbackGate(6)` throttling `text`, excess startup workers + `T=2` admission on `pattern`, and `floor=12` L3 ready-buffer eviction).

`StreamPool v2` (`84c06c7bc`, zero new `unsafe`, `src/placed/contiguous.rs` untouched) repairs all five defects (plus atomic stitched `across_eof` in `Segments::view`) and registers `bench-streaming-8gbs-v2-i9` (`budget_seconds=1900`, total ceiling spend `<= 2,854.03 s <= 3,000 s`) with:
- 6 paired arms across `[10, 2]` threads (`stock-D`, `cand-D`, `stock-J`, `cand-J`, `cand-lent-D`, `inmem-D`) over 60 paired rounds (2 batches × 30 rounds, 5 balanced 12-round cycles).
- Explicit `text@10T` `last_byte_s` guard, `pattern` at both `10T` and `2T`, paired `cand-lent-D` delivery diagnostic, and shipped `v0.5.42` `inmem-D` control.
- Evidence-repriced forecast: `wikidata@10T` ordinary `Read` `0.75–0.83` (`29.5–32.5 ms`, `6.45–7.11 GB/s`), `cand-lent-D` `0.85–0.94` vs `cand-D` (`26.0–28.5 ms`), `text@10T last_byte <= 1.00`, `pattern@10T 0.92–1.02`, `pattern@2T 0.98–1.02`.

incidents: none
