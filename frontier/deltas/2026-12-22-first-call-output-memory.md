claim: explore--first-call-output-memory
by: antigravity
outcome: done
evidence: docs/journal/2026-12-22-first-call-output-memory.md, research/explorations/first-call-output-memory/PRICING.md, research/explorations/first-call-output-memory/PREDICTIONS.md, research/explorations/first-call-output-memory/results/mem_model.md, research/explorations/first-call-output-memory/results/census.md, research/explorations/first-call-output-memory/results/strace_audit.md, research/explorations/first-call-output-memory/results/decomp.md, research/explorations/first-call-output-memory/results/kernels.md, research/explorations/first-call-output-memory/results/checks.txt
verdict: K1_chunked_mpw_128k KEEP (VM screen); K2_tile_nt_stream STOP

**#3872's `16.14 GB/s` / `52 ms` estimate is a cold-DRAM prefaulted RFO+writeback floor (`bw.c`), not the first-call fresh-output cost.** On fresh pages, `clear_page_erms` places zeroed lines into L1/L2, and stores overlap with decode; on i9 `stage-counters-i9` (`10t_direct` vs `10t_stream`), the entire fresh-output + un-fused cycle excess is ~279 core-ms (~28 ms wall at 10T, ~32 ms with `other_overhead`), not `52 + 8.4 = 60.4 ms`.

VM decomposition (`workers=4`, pin `4d84d9448edd`, frozen predictions `336213732643`, zero repo `src/` or queue edits, `#3871` untouched):
- `mem_model.c` (838.8 MB): `fresh_touch_1b` 209.2 ms is 98% of `fresh_write` 213.8 ms; `fresh_mpw_write_128k` 119.4 ms (0.600x, +0.75 ms over `mpw_only` 118.7 ms) beats 880 KiB (131.6 ms) and 4 MiB (156.4 ms, L2 spill cliff); `fresh_ntwrite` 277.8 ms (1.392x slower); `overlap_interleaved` 375.6 ms (+11.6% over sequential sum 336.5 ms).
- `census.md` / `decomp.md`: `wikidata-x4` is 100.00% `Program` (0 `SettledCopy`, 42.9% cross-worker), `distinct-1200` is 97.78% `Program` / 2.22% `RlePlan`; `D0 - D1` = 132–160 ms (fault+zero), `D1 - D2` = 22–24 ms (RFO+WB, 64% overlapped); `Vec::resize(cap, 0)` landmine (`D4_reuse_p0`) = 1,521–2,679 ms.
- `K1_chunked_mpw_128k` (first-call, 128 KiB page-aligned `MADV_POPULATE_WRITE` inside `Program::emit`/`Buffer::finish`, gated `>= 16 MiB`): **KEEP** — `wikidata-x4` 0.9337 [0.8918, 0.9775] default / 0.9479 [0.9121, 0.9850] jcc32 (exact hi 0.984967), `distinct-1200` 0.9387 / 0.8931, replicated independently in reuse p0 (52/56 paired wins across all 8 first-call Wikidata cells), RSS flat, guards clean, 16/16 verify + 3/3 refusal + 1,000/1,000 mutants + `RLIMIT_AS` parity + `strace` clean. Caveat (separate reuse suite): unconditional `mpw` on already-populated buffers costs +25–50 ms `sys` (`1.0458` on distinct default), so reuse APIs must skip it.
- `K2_tile_nt_stream` (64 KiB hot tile + aligned AVX2 NT stream + `sfence`): **STOP** — first-call `1.1020 / 1.1523` on `wikidata-x4`; reusable-buffer pass 1 (separate) `1.0404 / 1.0269` (`user` +65–76 ms tile copy outweighs VM 12 ms RFO saving). Scoped row appended to `frontier/dead-ends.tsv`.

Next decisive i9 test (not queued): after `#3871`'s `bench-direct-prefault-r2-i9` reads back, compare `direct-plain` vs `direct-mpw-block` (~880 KiB, overflows i9 256 KiB L2 by 3.5x) vs `direct-mpw-128k` (L2-resident) with `OFFCORE_REQUESTS.DEMAND_RFO` / `L2_RQSTS.MISS` counters and independent B5 review before any production promotion.

Utility: 3 | Separates `#3872`'s cold-DRAM ceiling from real fresh-output costs, exposes the L2-sized provisioning optimum (52/56 VM wins on K1), kills hot-tile NT streaming on both fresh and VM-reused paths, and documents the eager-resize and reused-mpw pitfalls.

incidents: none
