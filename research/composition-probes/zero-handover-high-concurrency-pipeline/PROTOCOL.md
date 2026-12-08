# Frozen Protocol: `zero-handover-high-concurrency-pipeline`

- **Investigation ID:** `decoder-composition--zero-handover-high-concurrency-pipeline`
- **Programme:** `decoder-composition` (`frontier/CAPABILITIES.md`, `frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `zero-handover-l3-bounded-pool`, `fused-nonopen-fallback-and-guard-routing`
- **Base pin:** `origin/master` `f1305143b45f7908dfe1228e57b6df4bf294ed36`
- **Draws on:**
  - `docs/journal/2026-12-03-composition-transfer/results.md` (`#2422`, i9-10900K bundle `composition-transfer/run-20261203T010743Z.tar.gz`)
  - `research/composition-probes/denser-anchor-quadspell-cycle-pool` (`#2391`)
- **Safety boundary:** `#![forbid(unsafe_code)]` across the entire probe crate (zero new `unsafe`; reuses existing safe/reviewed `mibz2`, `fused-scan-mtf`, `parallel-bitstream-scan`, and `#2391` libraries).
- **Effort & compute budget:** Bounded single-session investigation (<= 90 min wall, <= 20 min total local VM benchmark/Callgrind compute; zero workstation queue spend).

## 1. Problem Statement & Hypotheses

Physical i9-10900K evidence in `#2422` (`docs/journal/2026-12-03-composition-transfer/results.md`) established two sharp architectural facts about `#2391` (`da:ov:V2_a32_k12_dual2inl` / `inllong`):

1. **Zero-handover fused decoding + V2 dense-anchor kernel beats shipped `BzReader` at low concurrency** on real Wikidata ×4 (`1T`: `1,058.8 ms` vs `1,288.9 ms` = `0.821×`; `4T`: `290.4 ms` vs `311.0 ms` = `0.934×`), and completely removes production's `~140 ms` serial Huffman scanner ceiling (`5.99 GB/s` ceiling vs the `10 GB/s` destination).
2. **Yet `#2391` collapses at high concurrency and on non-Open workloads:**
   - Wikidata ×4 wall **regresses** from `194.25 ms` (8T) to `212.00 ms` (10T) and `220.94 ms` (12T), trailing shipped `BzReader` (`180.2 / 178.6 / 179.6 ms`, `1.078×–1.231×`).
   - `text` 1T trails shipped `BzReader` by `+47%` (`56.40 ms` vs `38.34 ms`), and `text` 4T–12T trails by `+11%–22%`.
   - `runs` (1.061) and `pattern` (1.025) suffer 8T guard HARM.

**Hypotheses to test:**
- **H1 (Non-Open fallback tax):** `#2391`'s `StreamOpenSink` routes non-Open blocks (`est_syms >= 32%` or chunk-0 bailout) through `KeepMaxRuns -> expand_maxruns_to_ll -> Segmented::invert_in_place -> rle::unrle -> crc::crc32`, paying 3 redundant full-block memory passes and byte-by-byte LF scattering instead of direct `MaxRuns -> LF` fill + fused reverse-segment RLE1+CRC32.
- **H2 (Small-block scratch bloat on Wikidata):** Real Wikidata (`431` blocks) mixes full Open blocks (`233`) with small/non-Open blocks (`198`), causing `#2391` workers to allocate and retain `v2.ll`, duplicate `col_fallback`, `bwt_out`, and/or `Segmented` scratch.
- **H3 (Pool L3/thread-oversubscription collapse & guard HARM):** `#2391`'s `pool.rs` spawns `t + 2` threads (12 at 10T, 14 at 12T), allocates `4 * t` output buffers (`36–43 MiB > 20 MiB` Comet Lake L3) with no `READY_BYTES` cap, runs uncapped concurrent `Segmented` walks, performs an O(done) `stale: Vec<u64>` scan under the global `Mutex` on every commit, and spawns a full thread pool even on tiny 1–10 block guard files (`runs`, `pattern`, `onebyte`).

## 2. Exact Semantics & Verification Contract

Every candidate arm must deliver:
1. **100% byte-exact SHA-256 parity** against `mibz2::BzReader` / libbzip2 on:
   - Real pinned `wikidata.bz2` (431 blocks, `209,700,196 B`, compressed SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`),
   - Pinned `text.bz2` (scale 4, `15,875,364 B`, raw SHA-256 `d28ec633...`),
   - All 5 guards: `records.bz2`, `random.bz2`, `runs.bz2`, `pattern.bz2`, `onebyte.bz2`,
   - Probe regime corpora: `keyed_r08.bz2`, `keyed_r13.bz2`, `open_low_rn.bz2`, `open_mid_rn.bz2`, `open_dense_rn.bz2`, `repo_docs_md.bz2`, `repo_src_rs.bz2`,
   - Chimeric Open->random and Open->text adversarial blocks, multi-stream concatenations, and planted false magic blocks.
2. **Exact `13/13` malformed-input `ErrorKind` parity** vs `mibz2::BzReader`.
3. **Paid end-to-end delivery:** every timed decode writes the full uncompressed output into one reused `Vec<u8>` (via `sink(&[u8])` -> `out.extend_from_slice`) and checks every block & stream CRC32.
4. **Streaming `Read` compatibility:** the zero-handover pool must also work from a chunked `impl Read` streaming source (`ChunkedStreamPool`), not only a pre-loaded full-file `&[u8]`.

## 3. Measurement & Decision Rules (Frozen Before Data)

- **Distinguish elapsed wall time from CPU time (`PERFORMANCE-POLICY.md §2c`):**
  - Every benchmark reports BOTH elapsed wall time (`Instant`) AND CPU time (`CLOCK_THREAD_CPUTIME_ID` at 1T, `CLOCK_PROCESS_CPUTIME_ID` at `t > 1`), with paired per-round candidate/baseline medians, bootstrap 95% CIs, win counts, and `IQR/median` validity (`VALID` if `<= 0.10`).
  - Explicitly label VM measurements as 2-vCPU Haswell VM diagnostics — never as physical i9-10900K wall proof.
- **Builds & cache state:**
  - Test both **default release** and **JCC-32B** (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), under both `WARM` and `COLD64M` (64 MiB L3-flush between arms) at `n >= 7` paired rotated rounds (`n = 11` for small/medium corpora, `n = 7` for 210 MB `wikidata.bz2`).
  - Run deterministic **Valgrind Callgrind** (`--cache-sim=yes --branch-sim=yes --D1=32768,8,64 --LL=2097152,16,64` for 8W i9-slice `L3_2M`, and `--LL=262144,8,64` for `L2_256K`) on real `wikidata` windows and `text` to quantify `Ir`, `Bcm`, `D1mr`, `L2`/`L3` misses without hypervisor noise.
  - Measure peak resident memory (`VmHWM`) and per-worker allocated heap across `t in {1, 2, 4, 8, 10, 12}` (note: on a 2-vCPU VM, `t = 4..12` wall time is oversubscribed and NOT a physical core scaling measurement; `t = 4..12` measures **memory footprint, `VmHWM`, slot/buffer residency, lock/overhead CPU, and guard small-file overhead**, while physical 4/8/10/12T elapsed wall scaling requires a registered §2c i9-10900K transfer screen).
- **Success / Stop Rules:**
  - **M1 (Non-Open fused fallback) WIN:** cuts `text` 1T CPU/wall >= 15% vs `#2391` `C1_da_bar_v2` (closing >= 50% of the gap to `C0_open_1t`), with `<= 1.01×` regression on `records`/`random` and `<= 1.00×` on `wikidata` 1T across both default and JCC-32B builds.
  - **M2 (L3-bounded streaming zero-handover pool) WIN:** (a) cuts `VmHWM` / live output-buffer residency at `t = 8..12` by >= 30% vs `#2391` `C2_da_ov_v2`, (b) eliminates `#2391`'s `runs` and `pattern` 8T overhead (`<= 1.00×` vs `C2_da_ov_v2`, beating `C0_ship`), (c) keeps `t = 1..2` total CPU & elapsed wall `<= 1.00×` vs `C2_da_ov_v2` on real `wikidata` and `text`, and (d) passes 100% streaming `Read` parity.
  - **Physical Transfer Handoff (§2c / `#2397`):** If the composed candidate passes exactness + M1 + M2 cleanly on real `wikidata`, `text`, and all 5 guards, record a concrete, pinned §2c physical i9-10900K transfer screen handoff (4/8/10/12T elapsed wall against `ship` and `#2391` `da:ov:V2`) without duplicating any held validation screen or editing `bench/workstation-queue.txt`.
  - **STOP:** If a mechanism fails exactness, regresses primary `wikidata` or guards without a clear repair lever, or exhausts the session budget, record the exact scoped obstruction and raw data.
