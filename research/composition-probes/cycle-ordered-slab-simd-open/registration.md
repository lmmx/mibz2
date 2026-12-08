# Frozen Pre-Data Experimental Contract: `decoder-composition--cycle-ordered-slab-simd-open`

- **Investigation:** `decoder-composition--cycle-ordered-slab-simd-open`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `cycle-ordered-code-tape-open-walk`, `stateless-cut-l1-simd-rle-crc`
- **Base commit (`origin/master`):** `4806dd53`
- **Draws on (provenance):**
  - `research/composition-probes/wide-overlaid-pipelined-open/REPORT.md` (`V2b_L16_S8_E2a_W4`: `StreamOpenSink + Slot4 + OverlaidAos6 + W4`)
  - `research/composition-probes/parallel-fused-open-pipeline/INVESTIGATION.md` (`SafeF4` parallel magic finder + `StreamOpenSink`)
  - `decoder-composition--decoupled-open-pipeline` (PR #2343: proved decoupled `K=8..12` chase MLP win and pure-safe SWAR streaming RLE1+CRC obstruction)

## 1. Research Question

Can **Cycle-Ordered Code-Tape Decoupled `K`-Lane Chase + Single-Slab L1d-Hot Stateless-Cut SIMD `AVX2 RLE1 + PCLMULQDQ CRC32` (`CO-L1RC`)** — implemented in 100% `#![forbid(unsafe_code)]` Rust calling `mibz2`'s existing safe `rle::unrle` and `crc::update_with` — simultaneously:
1. Escape `Walk::run::<4>`'s 4-lane MLP ceiling (`K = 8, 12` pure register-resident pointer chase with zero word spelling, zero slab writes, and zero `inline`/`lens` cache pollution during Phase A),
2. Eliminate `lanes::walk`'s two full-block `copy_within` passes (chunk permutation + tail insertion), eliminate `wide-overlaid-pipelined-open`'s separate `~900 KiB` `bwt_out` buffer, and eliminate cold-L3 whole-block `unrle` + `crc32` reads by spelling Phase B in exact `cycle_segs[0..num_cycle]` order into **one single L1d-hot slab** (`4/8/16 KiB`) flushed via an exact stateless RLE1 cut directly into `out` and immediately CRC'd while hot in L1d/L2, and
3. Compose additively with `SafeF4` + `StreamOpenSink (Slot4)` + `OverlaidAos6 (E2a)` to beat both shipped `mibz2` and `V2b_L16_S8_E2a_W4` end-to-end across `default` and `JCC-32B` builds in `WARM` and `COLD64M` L3-cold regimes?

## 2. Exact Stateless RLE1 Cut Theorem

In bzip2 RLE1 (`src/rle.rs`), a run fires iff 4 consecutive bytes are equal (`c, c, c, c`), followed by 1 count byte `extra ∈ [0, 255]`. For any valid stream prefix `S[0..fill]` starting from a clean RLE1 state and any interior index `cut` with `2 <= cut < fill`:

> If `S[cut - 2] != S[cut - 1]` and `S[cut - 1] != S[cut]`, then `unrle(S[0..fill]) == unrle(S[0..cut]) ++ unrle(S[cut..fill])` identically, and `S[cut..fill]` starts from a clean RLE1 state.

Proof: after reading `S[cut - 1]`, the parser cannot be in `pending_count` (requires 4 equal bytes ending at `cut - 1`, contradicting `S[cut - 2] != S[cut - 1]`) nor `run_len ∈ {2, 3}` (contradicting `S[cut - 2] != S[cut - 1]`). If `S[cut - 1]` was a count byte (`run_len = 0`), `cut` is already a clean boundary; if `run_len = 1`, `S[cut] != S[cut - 1]` resets the run on the very next byte identically whether split or not. If no interior cut exists in the trailing 64 bytes (e.g., homogeneous `c == count` stream), a `#[cold]` exact 3-byte stateful RLE1+CRC fallback preserves bit-exactness and `RunUnfinished` parity unconditionally.

## 3. Experimental Arms & Controls

### Track A — Walk + RLE1 + CRC32 Controlled Ablation (identical Open construction)
- `A0_w4_stitch`: Shipped 4-lane bounded-slab `lanes::walk` (`SLAB=4 KiB`, permute + tail shift) + whole-block `rle::unrle` + whole-block `crc::crc32`.
- `A1_d8_stitch`: Decoupled `K=8` chase (`B=128` mini-batches) + interleaved `4 KiB` slabs + permute + tail shift + whole-block `rle::unrle` + whole-block `crc::crc32` (isolates pure chase MLP without zero-stitch/L1-RLE-CRC).
- `A2_co_k4_s8`: Cycle-ordered `K=4` code tape + single `8 KiB` L1d-hot slab stateless-cut SIMD `unrle + crc32` (isolates zero-stitch + L1d SIMD RLE1+CRC at fixed `K=4`).
- `A3_co_k8_s4` / `A3_co_k8_s8` / `A3_co_k8_s16`: Cycle-ordered `K=8` code tape + single `{4, 8, 16} KiB` slab (L1d residency sweep).
- `A4_co_k12_s8` / `A4_co_k12_s16`: Cycle-ordered `K=12` code tape + single `{8, 16} KiB` slab (wider LFB MLP).

### Track B — Full End-to-End Native Composition (`t = 1` steal-free CPU & `t = 2` parallel sink)
- `P0_ship`: Shipped `mibz2::decode` / `BzReader::parallel(t)`.
- `P1_v2b_w4`: `wide-overlaid-pipelined-open`'s best `V2b_L16_S8_E2a_W4` (`StreamOpenSink + Slot4 + OverlaidAos6 + W4` + `bwt_out` + `unrle` + `crc32`).
- `P2_co_k8` / `P2_co_k12`: Full native composition (`SafeF4 + StreamOpenSink (Slot4) + OverlaidAos6 (E2a) + CO-L1RC`, zero `bwt_out`).

## 4. Corpora & Measurement Protocol

- **Primary Open corpora (4):** `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn` (exact deterministic generators matching `wide-overlaid-pipelined-open`).
- **Guard corpora (7):** `text`, `runs`, `pattern`, `onebyte`, `records`, `random`, `open_low_rn_runts`.
- **Builds:** BOTH `default` (`opt-level=3, codegen-units=1`) AND `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), pinned binary SHA-256s recorded.
- **Timing:** `n = 11` interleaved rotating rounds per cell on pinned CPU 0 (`taskset -c 0`), `CLOCK_THREAD_CPUTIME_ID` (steal-free CPU ns) for `t = 1` in both `WARM` and `COLD64M` (`64 MiB` L3 thrash between arms); paired geometric mean + 95% t-CI, validity bar `IQR/med <= 0.08` (`VOID` cells reported verbatim, never retried silently).
- **Dissection:** Valgrind Callgrind (`--cache-sim=yes`, `L1d=32K/8/64`, `L2=256K/8/64`, and `L3=2M/16/64` 8W i9-slice) + `objdump` hot-loop audit (instructions, stack spills, `vzeroupper = 0`) + peak heap/scratch & `VmHWM` audit.

## 5. Frozen Decision Rules

- **Rule 0 (Exactness & Safety — mandatory):** `#![forbid(unsafe_code)]`, `clippy -D warnings` clean, `0` mismatches across exhaustive stateless-cut theorem suite (`>= 46,000` cases), `11` corpora × all arms byte+CRC32 exact, `13/13` malformed `ErrorKind` parity, adversarial `alpha258`/`false_magic_8x`/`LONG > SLAB`/periodic multi-cycle blocks.
- **Rule 1 (Cache Traffic & Memory):** `P2_co_*` reduces `2 MiB L3 DLmw` by `>= 25%` (`<= 0.75x`) vs `P1_v2b_w4` across `4/4` primary corpora, keeps `2 MiB L3 DLmr <= 1.05x`, and eliminates the `~900 KiB` `bwt_out` buffer (`<= 0.35x` `P1_v2b_w4`'s `bwt_out + arena` scratch).
- **Rule 2 (Paid End-to-End CPU):**
  - **PASS:** On `COLD64M`, best `P2_co_*` achieves `<= 0.950x` (`CI_hi < 1.000`, `VALID`) vs `P1_v2b_w4` on `>= 3/4` primary corpora in BOTH `default` and `JCC-32B`.
  - **PARTIAL PASS:** Disjoint wins (`CI_hi < 1.000`, `VALID`) on `>= 3/4` primary corpora in at least one build OR Track A disjoint `<= 0.90x` vs `A0_w4_stitch`, with exact causal dissection of any gap.
  - **STOP / SCOPED OBSTRUCTION:** Fails Rule 2 after at most 2 justified mechanism rescues.
- **Rule 3 (Guards):** All 7 guard corpora `<= 1.03x` vs `P1_v2b_w4` (`CI_lo > 1.03` on any `VALID` cell = FAIL).

## 6. Finite Budget

- At most 3 implementation/rescue iterations (V1 initial build + ablation + Callgrind/objdump; V2 rescue if a clear microarchitectural bottleneck is exposed; V3 final frozen confirmation across `default` + `JCC-32B` + `MANIFEST.sha256`), strictly within one session (`<= 75 min` wall time, well before custody deadline `2026-12-02T21:31:06Z`).
- Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
