# Investigation Protocol: `decoder-composition--rle-certified-packed-direct-out`

- **Investigation ID:** `decoder-composition--rle-certified-packed-direct-out`
- **Programme:** `decoder-composition`
- **Mechanisms:**
  1. `rle-certified-packed-word16-direct-out` (**M1**)
  2. `two-tier-dense-anchor-packed-spell` (**M2**)
- **Draws on (provenance):**
  - `docs/journal/2026-12-03-composition-transfer/results.md` (#2422 physical i9 verdicts: `#2391` V2 dense-anchor kernel TRANSFERS at `0.928x` 1T / `0.962x` 8T / `0.969x` 10T vs `C2` on Wikidata ×4, and `0.821x` vs shipped `BzReader` at 1T)
  - `research/composition-probes/denser-anchor-quadspell-cycle-pool` (#2391 `V2_a32_k12_dual2inl` + M3 overlapping zero-handover pool)
  - `research/composition-probes/packed-word-direct-slab-open` (#2396 `PackedWord16` + two-tier `K=12->4` chase)
- **Safety & Scope:** 100% `#![forbid(unsafe_code)]` across the entire decoder library (`unsafe` confined strictly to `clock_gettime` in `src/main.rs`). Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

---

## 1. Question & Architectural Hypothesis

Physical i9-10900K measurements (#2422) confirmed that `#2391`'s separable dense-anchor kernel (`V2_a32_k12_dual2inl`) transfers cleanly to real hardware (`0.928x` vs `C2` at 1T, `0.962x` at 8T, `0.969x` at 10T on Wikidata ×4). However, Callgrind dissection of `V2_a32_k12_dual2inl` shows that **Phase B spelling + RLE1 + CRC32 + endpoint materialisation** still consumes **55%–72%** of total end-to-end instructions, including:
1. Two separate random dictionary loads per word (`lens[code]` + `inline16[code]`),
2. Writing every decoded BWT byte into an intermediate `16 KiB` `slab`, scanning the entire `slab` via `find_stateless_cut` + `rle::unrle`, and copying every byte a second time into `out`, and
3. Single-tier `K=12 -> 1` scalar tail drain in Phase A `chase_batch`.

**Mathematical Hypothesis (RLE-Clean Word Certification Theorem):**
In bzip2 RLE1 decoding, a contiguous byte sequence is unchanged by `unrle` iff it contains no 4 consecutive identical bytes (`xxxx`). Define a dictionary word $w$ to be **RLE-CLEAN** (precomputed once per unique dictionary word $w \in \text{dict}$, $O(nw) \ll O(m)$) iff:
1. $w$ contains no internal `xxxx` run, AND
2. Either $|w| = 2$ with $w[0] \ne w[1]$, OR $|w| \ge 3$ with $w[0] \ne w[1]$ (prefix streak $= 1$) and $\neg(w[|w|-1] = w[|w|-2] = w[|w|-3])$ (suffix streak $\le 2$).
(The symmetric variant $\text{pre} \le 2, \text{suf} \le 1$ is also measured in Stage 1 Census before selecting the winner.)

**Invariant:** Whenever the current RLE1 streak is $\le 2$ and an RLE-CLEAN word $w$ is emitted:
- At the boundary with the prior byte, the combined identical-byte streak is $\le 2 + 1 = 3 < 4$, and immediately resets to $1$ at $w[1] \ne w[0]$.
- No `xxxx` occurs inside $w$.
- At the end of $w$, because $w[0] \ne w[1]$, the ending streak is strictly contained inside $w$ and equals $2$ iff $w[|w|-1] = w[|w|-2]$ and $1$ otherwise ($\le 2$).
- Therefore:
  1. `unrle` is **provably the identity** over any contiguous run of RLE-CLEAN words starting from `state.run <= 2`.
  2. When a non-clean (`RLE-DIRTY`) word is encountered after $\ge 1$ RLE-CLEAN words, exact `RleState` is recovered in **O(1)** from the last two emitted bytes `(out[f-2], out[f-1])`, with **zero per-word RLE state tracking** in the hot loop.
  3. Packing `RLE_DIRTY_BIT = 0x40` into byte 15 of `PackedWord16` (`1..=15` clean inline, `0x41..=0x4F` dirty inline, `0x80` clean LONG, `0xC0` dirty LONG) means the **existing** inline check `wl < 16` (or 2-wide `(wl0 | wl1) < 16`) simultaneously proves BOTH inline `<= 15 B` AND RLE-clean with **zero extra hot-loop instructions**.

**Question:** Does composing RLE-certified `PackedWord16` direct-to-`out` emission (and its standard-`Vec` `SlabNoUnrle` sibling) with `#2391`'s `A=32` `Dual2Inl` + `#2396`'s two-tier `K=12->4` chase reduce paid end-to-end Open decode instructions, cache traffic, CPU time, and elapsed wall time below **both** `#2391` (`C3_v2_dual2inl`) and `#2396` (`C4_p3_packed_slab`), with zero guard regressions and a ready §2c physical i9 validation continuation?

---

## 2. Exact Controls & Candidate Arms

All controls and candidates live in the same standalone crate, share the identical `V2MaximalSink` + `Slot4 OutQ16` + `OverlaidAos6` front end and `fast_seg` non-Open fallback, and are verified byte-for-byte against `mibz2::decode` and libbzip2 semantics.

| Arm | Description |
|---|---|
| `C0_ship` | Shipped `mibz2::BzReader` (orientation only) |
| `C1_v2b` | `#2391` stitched 4-lane walk baseline (`OverlaidAos6 + Slot4`) |
| `C2_co16_k12` | `CO-L1RC` (`A=16, K=12, Orig`) |
| `C3_v2_dual2inl` | `#2391` physical-i9-transferring SOTA (`A=32, K=12` single-tier, separate `lens` + `inline16`, `Dual2Inl`, `slab + unrle + crc`) |
| `C4_p3_packed_slab` | `#2396` SOTA (`A=32`, two-tier `K=12->4`, `PackedWord16`, `spell_packed_leaf`, `slab + unrle + crc`) |
| `M1_packed_dual2_slab` | `PackedWord16` + `Dual2Inl` + two-tier `K=12->4` (`A=32`), still using `slab + unrle + crc` (isolates packing + dual2 + two-tier) |
| `M2_rlecert_slab_nounrle` | M1 + `RLE_DIRTY_BIT` word certification: skips `find_stateless_cut` and `rle::unrle` on clean runs, flushing `16 KiB` slab via `out.extend_from_slice` + `crc::update_with` (standard `out: &mut Vec<u8>`, zero `memset`) |
| `M3_rlecert_direct_out` | M1 + `RLE_DIRTY_BIT` word certification writing directly into a retained-length output buffer (`valid_len` tracked, zero `memset(0)` on blocks `2..N`, zero `slab` copy, zero `rle::unrle`, L1d-hot `16 KiB` `crc::update_with`, O(1) 2-byte state recovery + adaptive dirty-density bailout to `M1`) |
| `M4_rlecert_direct_inl1` | M3 + 2-instruction inline fast path for 1-byte words (`wl == 0x41` when `b != prev_byte`), tested if Stage 1 census shows material 1-byte word share |

---

## 3. Corpora, Builds & Measurement Discipline (§2c / #2397)

- **Builds:** Rust `1.99.1` (`--release`), tested in **both** `default` (`RUSTFLAGS=""`) and `JCC-32B` (`RUSTFLAGS="-C link-arg=-Wl,--x86-align-branch-boundary=32 -C link-arg=-Wl,--x86-align-branch=jcc+fused+jmp"`).
- **Primary Open Corpora** (deterministic `gen_corpora.py`, identical to `#2391`/`#2396`/`#2408`): `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn`.
- **Guard Panel (8 corpora):** `text`, `records`, `random`, `runs`, `pattern`, `onebyte`, `rle_dense_open`, `open_low_rn_runts`.
- **Wall vs CPU Distinction (§2c):** This host is a 2-vCPU Xeon VM. Every timing table explicitly reports **both** elapsed wall time (`Instant`) and steal-free CPU time (`CLOCK_THREAD_CPUTIME_ID` at 1T, `CLOCK_PROCESS_CPUTIME_ID` at 2T), with IQR/median validity (`<= 0.10`), paired ratio medians, 95% bootstrap CIs, and round win counts. Physical i9-10900K wall-time transfer is explicitly reported as **UNKNOWN** until a §2c physical screen executes.

---

## 4. Frozen Decision Rules & Finite Budget

- **Rule 0 (Exactness & Safety — Hard Gate):**
  - `#![forbid(unsafe_code)]` on 100% of decoder library; `cargo fmt --check`; `cargo clippy --release --all-targets -- -D warnings`.
  - All unit tests pass, including exhaustive RLE-clean boundary/adversarial proofs (`RunUnfinished`, `c == count`, dirty/clean/dirty transitions, 1B-word 4-runs, periodic/chimeric/multi-stream, `13/13` malformed `ErrorKind` parity on sequential + overlapping pool).
  - `0` byte or CRC mismatches across all 12 corpora × all arms × both builds.
- **Rule 1 (Deterministic `Ir`, Cache & Heap — Valgrind Callgrind `L2=256K` and `L3=2M`):**
  - Winning challenger cuts total end-to-end `Ir` strictly below both `C3_v2_dual2inl` and `C4_p3_packed_slab` on `4/4` Open corpora (`<= 0.95x C3` on at least `2/4` corpora), preserves `L3_2M DLmw <= 0.35x C1_v2b` and `L3_2M DLmr <= 1.02x C3_v2_dual2inl`, and keeps `walk_bwt_kib < C3_v2_dual2inl` (`0 B` `lens`, `0 B` `bwt_out`).
- **Rule 2 (Paid End-to-End 1T & Isolated Walk+RLE+CRC — `n = 11` paired alternating rounds, `COLD64M` & `WARM`, `default` + `JCC-32B`):**
  - Winning challenger beats `C3_v2_dual2inl` (`CI_hi < 1.00`) on `>= 3/4` Open corpora in Track A (`Walk+RLE1+CRC32`) and full 1T end-to-end Track B across both builds, with zero Open regressions (`CI_lo <= 1.01`).
- **Rule 3 (8 Guards & `t = 2` Overlapping Pool — `n = 7` guards, `n = 9` pool, `COLD64M`, both builds):**
  - Zero `VALID` regressions `CI_lo > 1.03` vs `C3_v2_dual2inl` across all 8 guard corpora in both builds.
  - `t = 2` overlapping zero-handover pool with retained-len recycled buffers maintains or improves total CPU and wall vs `C3_v2_dual2inl` pool.
- **Finite Budget:** At most 60 minutes total execution and at most 2 iterations (Stage 1 Census + Screen -> Stage 2 Refinement if justified -> Frozen Confirmation + Callgrind + Guards + §2c Handoff). Stop on decisive obstruction or exhausted budget.
