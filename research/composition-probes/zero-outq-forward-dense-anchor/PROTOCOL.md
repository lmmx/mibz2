# Frozen Protocol: Zero-OutQ16 Forward Dense-Anchor Construction (`decoder-composition--zero-outq-forward-dense-anchor`)

**Claim:** `decoder-composition--zero-outq-forward-dense-anchor`
**Base pin (`origin/master`):** `f1305143b45f7908dfe1228e57b6df4bf294ed36`
**Frozen before data:** 2026-12-03
**Provenance (`--draws-on`):**
- `docs/journal/2026-12-03-composition-transfer/results.md` (#2422 physical i9 verdicts)
- `research/composition-probes/denser-anchor-quadspell-cycle-pool` (#2391 Forward Dense-Anchor `V2_a32_k12_dual2inl` / `inllong` + `Slot4 OutQ16`)
- `research/composition-probes/direct-mtf-openlf-reverse-simd` (#2392 Zero-`OutQ16` `u16_buf` Reverse `OpenLF` + `V4` 10T/12T i9 win)

## 1. Architectural Question

Physical i9-10900K evidence in #2422 revealed an asymmetric split between the two compositions:
1. **#2391 Forward Dense-Anchor `V2` (`A=32, K=12, Dual2Inl/InlLong`)** delivers the strongest 1T and 4T Wikidata wall time (`0.928` vs `C2` and `0.821` vs shipped `BzReader` at 1T; `0.946–0.971` at 4–12T) because Forward spelling, Forward AVX2 RLE1, Forward PCLMULQDQ CRC32, and inlined fast-LONG slab copies have no reverse-orientation tax. However, it still builds Forward edges through `Slot4 OutQ16` inside `out: Vec<u8>` (pre-zeroing `bound + 16` bytes of `out` and 256-way scattering into `out` before reading it back).
2. **#2392 Zero-`OutQ16` `V4` (`CO-L1RC-LF`)** regressed Wikidata at 1T (`1.043`) and 4T (`1.042`) due to Reverse OpenLF, yet **beat** matched Forward `OutQ16` (`C3`) on Wikidata at 10T (`0.990`) and 12T (`0.968`) because eliminating `OutQ16` cut L3 read misses by `-36%` and L3 write misses by `-7%..-35%`.

**Question:** Can we eliminate `OutQ16` (and all pre-touch / `memset` of `out`) **inside Forward Dense-Anchor decoding** via Zero-`OutQ16` Forward Sequential-Tape or Coarse-Radix wiring (`V1_SeqDirect`, `V2_SeqL1Buf`, `V3_Radix16`), reusing the worker-private `TapeArena.tape` buffer and keeping `#2391`'s exact Forward `OverlaidAos6` + `V2_a32_k12_dual2inl`/`inllong` walk — capturing **both** Forward `V2`'s 1T/4T speed and Zero-`OutQ16`'s L3-traffic savings (plus zero-replay `O(pos)` chimeric bailout and zero non-Open `out` zero-fill) with `#![forbid(unsafe_code)]` and zero guard regressions?

## 2. Exact Semantics & Verification Contract (Mandatory Gate)

Every arm must satisfy **100% parity** before any timing is accepted:
- **Bit-exact Forward `edges` equivalence:** On every Open-admitted block of real pinned `wikidata.bz2`, `text`, guards, and probe-regime corpora, `V1_SeqDirect`, `V2_SeqL1Buf`, and `V3_Radix16` must produce **bit-for-bit identical** `edges[..m]`, `extra`, `mark`, `bits`, `inline16`, `lens`, and `spelling` to matched `Slot4 OutQ16` (`C2_2391_defoutq`).
- **Full-output SHA-256 & length parity vs `mibz2::BzReader` (and libbzip2)** across all corpora:
  - Primary real corpora: pinned `wikidata.bz2` (all 431 blocks: 233 Open + 198 Non-Open, `bench/wikidata.json`), `text` (`ab gen 4`, ~15.9 MB).
  - Secondary guards: `records`, `random`, `runs`, `pattern`, `onebyte` (`ab gen 4`).
  - Open probe-regime corpora: `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn` (`gen_corpora.py`).
- **Edge & chimeric tests:** zero-length block, `m < 256` runts, `orig_ptr` inside a thick strip (left/right splits), non-injective `seq_to_unseq` merging, chimeric dense blocks triggering `O(pos)` `reconstruct_ll_prefix` bailout, wide-word blocks (`!fits`), and `13/13` malformed-input `ErrorKind` parity vs `mibz2::BzReader`.
- **Memory safety:** `#![forbid(unsafe_code)]` across the entire probe crate.

## 3. Controls & Challenger Arms

All Open arms share the exact same `V2MaximalSink` (AVX2 fused Huffman+MTF), `induced_aos6_overlay`, `cycle_tape::walk_cycle_rle_crc`, `Segmented` Non-Open fallback, and test harness:
- **`C0_ship`**: shipped `mibz2::BzReader` (`new` at 1T, `parallel(t)` at `t > 1`).
- **`C1_2391_orig`**: exact `#2391` `V2_a32_k12_dual2inl` (and `inllong`), initializing `Slot4 OutQ16` inside `out` before Huffman (as tested in #2422).
- **`C2_2391_defoutq`**: **fair matched Forward `OutQ16` control** — identical `#2391` `V2_a32_k12_dual2inl` (and `inllong`), except `Slot4 OutQ16` (`out.resize`) is deferred until `promote_prefix_to_open_stream` fires, so Non-Open blocks never touch/zero `out`. This separates the Non-Open `out.resize` fix from the Open Zero-`OutQ16` wiring mechanism.
- **`V1_SeqDirect`**: Zero-`OutQ16` sequential `u16` thin-run tape written directly into `TapeArena.tape` (`0 B` extra heap, `0 B` `OutQ16`, `0 B` `out` touch before walk) -> Pass 2 direct 256-cursor Forward scatter (`wire_fwd_seq_direct`) -> Forward `V2_a32_k12_dual2inl` (and `inllong`), with `O(pos)` zero-replay chimeric bailout.
- **`V2_SeqL1Buf`**: Same Zero-`OutQ16` Pass 1 (`TapeArena.tape`), Pass 2 stages writes in an 8 KiB L1d-resident `[[u32; 8]; 256]` write-combining buffer (`wire_fwd_seq_l1buf`) flushing contiguous 32 B bursts to `edges` -> Forward `V2`.
- **`V3_Radix16`**: Zero-`OutQ16` 16-bucket coarse-radix (`c >> 4`) Pass 1 into a flat 256-entry slabbed `u32` pool (`16` active cache lines = `1 KiB` L1d, `0 B` `out` touch) -> Pass 2 16-stream sequential-bucket Forward wiring (`wire_fwd_radix16`, `16` active byte cursors = `256 B` + `16` active `edges` write streams = `1 KiB` L1d) -> Forward `V2`.
- **`V4_AdaptA`**: Winning Zero-`OutQ16` Forward builder composed with adaptive anchor density `A(m) in {16, 32, 64}` (`CycleWalkMode::COMP_ADAPT_K12_DUAL2INL` / `INLLONG`).

## 4. Measurement Protocol (Distinguishing Elapsed Wall, CPU, Cache, and Cold-Slot Coupling)

Host: 2-vCPU Intel Xeon @ 2.30 GHz (Haswell/AVX2/BMI2, Linux VM). Per `PERFORMANCE-POLICY.md §2c` and `#2397`, VM measurements are **diagnostic only** and never substitute for physical i9-10900K elapsed wall-time validation. We explicitly separate:
1. **Track A (Isolated Construction + Full Open Block, 1T):**
   - Steal-free thread CPU (`CLOCK_THREAD_CPUTIME_ID`) AND elapsed wall (`Instant`), paired rotating rounds (`n = 9` on `wikidata.bz2`, `n = 11` on `text`/guards/regime), reporting median, paired ratio vs `C2_2391_defoutq` and `C1_2391_orig`, bootstrap 95% CI, and IQR/median validity (`<= 0.10`).
   - Run under BOTH default baseline build (`--release`, no `RUSTFLAGS`) and JCC-32B aligned build (`-C link-arg=-Wl,-z,relro` / `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) where applicable, and both WARM and COLD64M (64 MiB LLC flush between arms).
   - **Cold-16-slot output-ring stress (1T):** Decode every block into rotating recycled output buffers (`16` × 1 MiB = 14.4–16 MiB ring, matching production/pool concurrency where `out` buffers arrive cold from L3/DRAM!) to isolate the exact L3-traffic effect of never touching/zeroing `out` during Pass 1 & 2.
2. **Track B (Valgrind Callgrind 8W-i9-Slice Cache Simulation):**
   - Exact deterministic `Ir`, `D1mr`, `D1mw`, `L2_256K` (`DLmr`/`DLmw`), and `L3_2M` (`DLmr`/`DLmw`, modeling 1 worker's 2 MiB slice of the i9-10900K's 20 MiB L3 at 8–10 workers) on real `wikidata.bz2` Open blocks (`233` blocks), `text`, and `open_mid_rn` / `keyed_r13`.
   - Exact per-worker heap breakdown (KiB) and peak RSS.
3. **Track C (2T Overlapping Zero-Handover Pool Coupling):**
   - Paired elapsed wall AND total process CPU (`CLOCK_PROCESS_CPUTIME_ID`) at `t = 2` on `wikidata.bz2`, `text`, and guards comparing `C0_ship`, `C1_2391_orig`, `C2_2391_defoutq`, and the winning Zero-`OutQ16` Forward arm(s).

## 5. Frozen Decision Rule & Budget

- **Budget:** Bounded to this single investigation (<= 3 h lease, <= 3 variant refinement rounds).
- **Success (advances to §2c physical i9 transfer-screen continuation):** At least one Zero-`OutQ16` Forward arm passes 100% parity + all 5 guards (no secondary regression > 3% vs `C2_2391_defoutq` or `C1_2391_orig`), AND demonstrates on real `wikidata.bz2`:
  - Either a credible paid 1T/cold-slot win over matched `C2_2391_defoutq` (CI high < 1.00) with lower or equal `L3_2M` cache traffic and worker heap, OR
  - Near-parity 1T CPU (`<= 1.01x` vs `C2_2391_defoutq`) coupled with a substantial deterministic `L3_2M` read/write miss reduction (`>= 10%` `DLmr` or `DLmw` reduction on real Wikidata Open blocks, directly predicting 8–12T physical i9 wall gain per #2422's `V4` scaling transfer).
- **Scoped obstruction / STOP:** If every Zero-`OutQ16` Forward wiring mechanism (`V1` direct scatter, `V2` L1-buffered scatter, `V3` 16-bucket coarse radix) either regresses real Wikidata 1T CPU beyond `1.02x` vs `C2_2391_defoutq` without compensating `L3_2M` miss savings, or fails to reduce `L3_2M` misses relative to `C2_2391_defoutq`, record the exact obstruction and raw numbers cleanly without pretending a win.
