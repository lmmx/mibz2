claim: scanner-post-a3-direct-u8-avx2
by: codex
outcome: done
evidence: e52cb3e7; 68a776652361f007083f820881a958fe0a5bffac; f97efb40; fe95e11e24a0d2305d1c503a98e782dbd97d3535

**Decision:** Retain the deferred serial compact-handover route at `idea`. Newly merged fused-scan-MTF research changes the reuse question, but does not supersede this package. No admission, source edits, timing run or frozen-gate change.

**Cold source comparison:** Fetched `build/scanner-post-a3-direct-u8` by name and inspected G1 `f97efb40:src/huff.rs`, alongside #2199's pinned `research/fused-scan-mtf/src/fused_huff.rs`.

| Mechanism | What #2199 actually implements | Consequence |
|---|---|---|
| Direct persistent SymBuf write | `CHUNK_STOP=4064`, bounded `chunk.bytes`, and `sink.flush_chunk` (lines 42, 648-666) | Chunk is the local MTF interface; direct persistent storage is a different consumer contract, not an interchangeable deletion. |
| Four-step overlapped K=1 refill | `SINGLE_STEPS=4` (36), fourth-step refill after lookup (622-627, 681-686) | Already present; do not add its historical saving to a fused-baseline projection. |
| Inline SubLut hit | `slow!` calls `decode_entry_slow` (596), still cold and `inline(never)` (734-750) | Distinct candidate remains; no fused measurement establishes its gain. |
| Single-write K=3 builder | `build_into` calls `fill_lut` then `fill_triples` (324-327) | G1's separate `build_into_single_write` (444 onward) is absent; a reusable candidate, not an adopted result. |

**Why retain:** The latest work shares one submechanism and removes the widened handover by changing where MTF runs. It does not deliver the other three operations on this claim's serial compact-handover baseline. Existing `u8-syms-handover-build` remains the frozen prerequisite; existing `decoder-composition-capability` can evaluate reuse without a duplicate claim or implementation here. The prior 1 December readback's recipe, plan and B5 limitations remain binding.
**Validation:** Source-only comparison; historical timing claims and raw TSVs were not re-scored. TOML comparison confirms only `question` changed; `stop_test`, `done_when`, status, owned paths and mechanisms are unchanged. `frontier.py check` and `git diff --check` pass.
**Incidents:** none
**Utility:** 1 | Prevents double-counting K=1 and identifies two untested reusable operations without reopening a deferred build.
**Enjoyment:** 2. **Strain:** 1.

**Retain obligations:** 47f826da088a | Fusion shares K=1 refill but leaves distinct serial and reusable table/SubLut operations; compact-handover and frozen adoption prerequisites remain.
