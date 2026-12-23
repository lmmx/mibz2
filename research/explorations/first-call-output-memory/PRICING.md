# Single-Call Output-Memory Pricing (`explore--first-call-output-memory`)

22 December 2026. All VM timings are from a 4-vCPU Intel Xeon KVM VM (`Skylake-SP`, family 6 model 85, Linux `6.18.65`, 2 MiB L2/core, 38.5 MiB L3, `thp=[madvise]`, `defrag=[madvise]`). They are NOT i9-10900K timings. Source pin: `4d84d9448edd36b86dda62a448cad677af9017c6`.

---

## 1. What `#3872`'s `16.14 GB/s` / `52 ms` Estimate Actually Measures

PR `#3872` cites `research/composition-probes/i9-bandwidth-budget` (`bw.c`, 10T, i9-10900K):
- `write` (ordinary stores): **16.14 GB/s** → `838.8 MB / 16.14 GB/s = 52.0 ms`.
- `ntwrite` (non-temporal stores, no RFO): **37.63 GB/s** → `22.3 ms`.
- `#3872` then *adds* `52 ms` + `≈ 8.4 ms` first-touch faults sequentially (`≈ 60.4 ms` of the `83.88 ms` 10 GB/s target).

Inspecting `bw.c` (`alloc_region`, lines 141–146) shows what `16.14 GB/s` actually measures:
1. **Prefaulted cold DRAM write-allocate (RFO) + dirty writeback ceiling:** `bw.c` allocates 64 MiB per thread (3× the 20 MiB L3) and calls `memset(p, 0x5A, n)` *before* timing. Every store therefore misses L2 and L3, pulls a 64-byte line from DRAM for ownership (RFO), overwrites it, and writes it back dirty on eviction (~2× DRAM bytes per logical byte).
2. **It is NOT fresh-page provisioning:** `bw.c` takes zero page faults and performs zero kernel `clear_page_erms` during timing.
3. **It is NOT sequential with decoding, and fresh-page zero-fill partially replaces RFO:** When writing into fresh anonymous pages, Linux's `clear_page_erms` brings the 4 KiB page directly into L1/L2 cache as dirty-zeroed lines. The immediately following `spell_program_page` stores hit L1/L2 instead of issuing a DRAM RFO!
   - Proof from `results/mem_model.md` (VM, `T=4`, 838.8 MB = 204,786 pages):
     - `prefault_write` (cold RFO+WB, `bw.c` analog): **61.92 ms** (13.55 GB/s, `minflt=43`, `sys=2.3 ms`)
     - `prefault_ntwrite` (no-RFO ceiling): **38.72 ms** (21.66 GB/s, `minflt=43`, `sys=1.1 ms`)
     - `fresh_touch_1b` (1 byte/page, zero full stores): **209.18 ms** (`minflt=204,831`, `user=145.4 ms`, `sys=542.6 ms`) — **98% of `fresh_write` (213.81 ms)**!
     - `fresh_mpw_only_880k` (batched `MADV_POPULATE_WRITE`, no stores): **118.67 ms** (`user=0.0 ms`, `sys=407.8 ms`)
     - `fresh_mpw_write_128k` (128 KiB `MADV_POPULATE_WRITE` + immediate stores): **119.42 ms** — **only +0.75 ms above `mpw_only`!**
     - `fresh_all_mpw_then_write` (upfront full-buffer `MADV_POPULATE_WRITE`, evicting to DRAM, then stores): **154.95 ms** (`prov=119.24 + store=35.56 ms`) — evicting pages cold adds +35.5 ms of redundant DRAM traffic!
     - `fresh_ntwrite` directly on unmapped pages: **277.76 ms** (`1.392×` SLOWER than ordinary stores).
4. **Overlap and actual i9 cost:**
   - On VM matched `decode_parallel` (`results/decomp.md`, `wikidata-x4`, `default` / `jcc32`, `workers=4`):
     - `D0_fresh`: `668.03 / 670.78 ms` (`sys=600.6 / 607.7 ms`, `minflt=210,948`)
     - `D1_prefault_cold`: `536.14 / 510.94 ms` (`0.8180 / 0.7751`) — removes **131.9 / 159.8 ms** of fresh-page fault + zero-fill.
     - `D2_scratch_sink`: `513.97 / 486.70 ms` (`0.7727 / 0.7267`) — removes an additional **22.2 / 24.2 ms** of cold DRAM RFO + writeback (NOT 61.92 ms: **64% is hidden/overlapped** or absorbed by `Plan` work; note that in `mem_model` `overlap_interleaved` vs `sum` was `+39.06 ms` / 111.6% because fresh zeroing evicted the synthetic chase working set from L1/L2, showing that provisioning *interferes* with cache-resident compute!).
   - On **i9-10900K** (`stage-counters-i9`, `10t_direct` vs `10t_stream`, `research/cost-map/results/i9-prices.json`):
     - `10t_direct` `spelling + rle1 + crc` = `2,174 + 71 + 254 = 2,499 M cyc` (`~511 core-ms` at 4.88 GHz).
     - `10t_stream` fused `spell_settle` = `1,139 M cyc` (`~232 core-ms`).
     - Total gap = `1,360 M cyc` (`~279 core-ms ≈ 28 ms` wall at 10T), of which `spelling` IPC drops from `2.19` to `1.06` (`40.5%` backend bound). Even including `other_overhead` (`+199 M cyc`), the entire fresh-output + un-fused tax on the i9 is **~28–32 ms wall** — far below `#3872`'s naive additive `52 + 8.4 = 60.4 ms`!
   - **Verdict on `#3872`'s estimate:** `52 ms` is **a cold-DRAM write-allocate bandwidth floor** (already prefaulted, zero faults, zero overlap, zero L1/L2 reuse after `clear_page_erms`). It is **neither** the true fresh-output wall cost **nor** an irreducible limit: on fresh output, kernel zero-fill can satisfy store lines in cache, **and** if you write sequentially without RFO (or avoid fresh pages via caller buffer reuse), DRAM writes drop to the ~22.3 ms (10T NT) rate, while page-fault batching cuts per-fault overhead.

---

## 2. Single-Call Pricing of Candidate Mechanisms

Every cost below is priced for a **single fresh-output `decode_parallel` call** (setup, syscalls, cache traffic, copies, synchronization, memory/RSS):

| # | Mechanism | Setup / Extra Cost | Target Cost Removed (VM `wikidata-x4`) | Cache / Sync / Memory Notes | Decision |
|---|---|---|---|---|---|
| 1 | **`K1_chunked_mpw_128k`**: in-loop 128 KiB page-aligned `MADV_POPULATE_WRITE` inside `Program::emit` and `Buffer::finish`, gated on `shape.capacity >= 16 MiB` | ~6,400 `madvise` syscalls (~1–3 ms CPU), 1 atomic load/chunk, 0 extra threads, 0 extra bytes | `mem_model`: `213.8 → 119.4 ms` (`0.600×`), beating `880 KiB` (`131.6 ms`) and `4 MiB` (`156.4 ms`). Expected ~9% wall cut (`K1/K0 ≈ 0.91`) on `wikidata-x4` | **Critical on i9:** i9 L2 is **256 KiB** (4× smaller than VM's 2 MiB L2). Whole-block ~900 KiB `MADV_POPULATE_WRITE` (#3871) overflows i9 L2 by 3.5×, evicting zeroed lines before `spell` touches them; 128 KiB stays **L2-resident**. Clean fallback on `madvise` error. | **SELECTED (Kernel 1)** |
| 2 | **`K2_tile_nt_stream`**: keep `spell_program_page` unmodified writing into a recycled 64 KiB L1/L2-hot tile → `crc::update_with` on hot tile → aligned AVX2 `_mm256_stream_si256` to `dst` + one `_mm_sfence()`/block | 1 extra hot-tile copy (`~839 MB` L1/L2 read + NT write); 64 KiB recycled buffer/worker (+256 KiB total) | On **fresh** output: **negative** (expected `+5..+18%` slower: NT stores on unmapped pages take fault + WC buffer stall + L1/L2 snoop). On **reusable** pass 2+: `reuse_pass2_ntwrite` = `27.0 ms` vs `39.0 ms` write (`-12 ms` DRAM RFO on VM; on i9 `37.6 vs 16.1 GB/s`). | Distinct from `#3655` (no `NtCrcWriter` 64 B literal-loop tax, no `MADV_HUGEPAGE`). Tests cleanly whether hot-tile + NT beats stock on first-call (expected STOP) AND separately on reusable buffers. | **SELECTED (Kernel 2)** |
| 3 | Same-worker `st.front` fast-path + `TILE=8 KiB` | Small lock-free fast path; 0 unsafe | `prog_crc_ms` is `71.8 ms` summed (~18 ms wall); `fresh_write_crc8k` vs `crc32k` = `192.8 vs 192.4 ms` (flat!). Ceiling ≤ 1–2%. | Too small to justify a kernel slot against K1/K2. | Not selected |
| 4 | Direct-route copy elimination | None — no copy exists | `results/census.md`: **0.000% `SettledCopy`**, **100.00% `Program`** on `wikidata-x4` (0 extra copy), **97.78% `Program` + 2.22% `RlePlan`** on `wikidata-distinct-1200`. | Only `<8`-core fallback (`whole::assemble`, `894.94 vs 668.03 ms`) copies finished blocks. | Ruled out by census |
| 5 | Disjoint-PMD / `ptl_strided` scheduling | Out-of-order block-to-offset assignment / PMD tracking | `mem_model`: `ptl_strided` saved `118 ms sys` vs `ptl_adjacent` (`201.6 → 176.0 ms`) on unbatched `#PF`. | `MADV_POPULATE_WRITE` already batches PTE lock acquisition per PMD (`sys 665 → 408 ms`). Subsumed by K1. | Subsumed by K1 |
| 6 | Prior STOPs (explicitly NOT repeated) | — | — | Unconditional `MADV_HUGEPAGE`/`MAP_HUGETLB` (`#3655`, `#3709` dead-ends row 190: compaction stalls 1.6–9.6×); helper-thread prefaulting (`#3247` row 169, `#3709` row 191: CPU/VMA contention +166 MiB VmPeak); upfront full-capacity `MADV_POPULATE_WRITE` (row 191 + our `fresh_all_mpw_then_write` `154.95 ms`, +117 MiB HWM); `mremap` slab stitching (non-page-aligned block sizes + `mmap_write_lock` + TLB shootdowns); eager `Vec::resize(cap, 0)` (our `D4_reuse_p0` = `1521–2679 ms`, 2.9–3.4× slower!). | Do not repeat |

---

## 3. Non-Duplication of `#3871`

- `#3871` registers `bench-direct-prefault-r2-i9` using whole-block `MADV_POPULATE_WRITE` inside `Work::Finish` (~880 KiB per call on Wikidata).
- This investigation does **NOT** implement, stage, benchmark, or queue whole-block `MADV_POPULATE_WRITE`, and does **NOT** modify `research/whole-output-provisioning/` or any recipe/queue file.
- `K1_chunked_mpw_128k` specifically tests **L2-resident sub-block chunking (128 KiB)** inside the spelling/emit loop (addressing the i9 256 KiB L2 spill and the `119.4 vs 131.6 ms` gap seen in `mem_model.c`).
- `K2_tile_nt_stream` specifically tests **unmodified-speller 64 KiB hot-tile + aligned AVX2 NT streaming** with strict separation between first-call and reusable-buffer results.
