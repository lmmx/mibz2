# Frozen Protocol: First-Use Strip-Memoized Direct Inversion & Relative-Destination Origin

- **Investigation:** `decoder-composition--first-use-strip-island-origin`
- **Mechanisms:** `first-use-strip-memo-direct-output`, `first-use-relative-donor-settlement`
- **Base commit:** pinned `origin/master` (`6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`)
- **Corpus:** pinned `wikidata.bz2` (431 blocks, 209,700,196 decoded bytes, 209,706,557 pre-RLE1 bytes, SHA-256 verified via `bench/wikidata.py` against `bench/wikidata.json`)
- **Draws on:**
  - `research/composition-probes/island-loans-i9` (PR #3053 / #3090, 44.18 ms registered / 26.21 ms exploratory supplied evaluator on i9)
  - `research/composition-probes/loan-residency` (PR #3101, cyclic rank extent & overlap-free certificate)
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1411-inverse-placements.md` (first-use whole-strip backward inversion `Ink` reference)
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1544-inverse-i9.md` (i9 physical readback)

## 1. Bounded Question

Can compact **first-use whole-strip memoization** directly from already-paid `mibz2::runs::Runs`—eliminating `endpoint.rs` interval-exchange elimination, `HashMap` interning, and the 301 MB intermediate island programme—economically achieve:
1. single-pass self-referring output-as-dictionary inversion (`h = 0`),
2. direct-to-post-RLE1 relative-destination expansion using diagonal `I(aaaa)` / `Ψ⁴Q` / `Ψ⁵Q` halo-free strip boundaries (zero 209.7 MB pre-RLE1 intermediate buffer, zero dense `unrle` pass),
3. thresholded first-use thick-excursion acquisition (`h > 0`), or
4. per-block hybrid routing paired with shipped `mibz2::bwt::OpenCells`,

on a **complete acquisition-to-delivery cost ledger** (MTF/Runs front + count/halo discovery + strip setup + inversion/evaluation + RLE1 if any + CRC-32 + ordered fold + peak scratch memory)?

## 2. Exact Contract & Arms

All code in `research/composition-probes/first-use-strip-island-origin/` is pure safe Rust (`#![forbid(unsafe_code)]`), linked against `mibz2` (`--release --locked --features moonshot`, zero edits to `src/`).

| Arm | Description | Paid stages charged |
|---|---|---|
| `B0_open_paid` | Shipped production path: `runs::front` → `OpenCells::invert_runs` → `rle::unrle` → `crc32` → `fold` | `front + open_invert + unrle + crc_fold` |
| `B1_ref_firstuse` | Faithful Rust port of `firstwrite.hpp` `Ink(h=0)` (24-byte `Place`, `page[x >> 4]`, slice copies) → `rle::unrle` → `crc32` → `fold` | `front + setup + ink_walk + unrle + crc_fold` |
| `F1_compact_firstuse` | Compact L2-friendly `h = 0` first-use: 4-byte `ends` + 8-byte bit-packed `meta` (leaf / unsealed / sealed `(to, start, len)` in one `u64`), tunable `page` shift, guarded 16B/32B overlapping fast copies → `rle::unrle` → `crc32` → `fold` | `front + setup + ink_walk + unrle + crc_fold` |
| `F2_direct_rle1_firstuse` | Compact `h = 0` first-use **directly into final post-RLE1 output**: diagonal `I(aaaa)` → `D = Ψ⁴Q` → `E = Ψ⁵Q` + overlap-free & extent certification from `Runs`; splits only the 5-row halos around count sites as non-memoizable leaves so every sealed donor copy in `final_out` is already post-RLE1 expanded; right-to-left `pending_repeat` expansion on `E` rows; falls back cleanly to exact `F1 + unrle` on any overlap-hazard or `N_out >= 2^20` block → `crc32` → `fold` (ZERO pre-RLE1 buffer, ZERO `unrle` pass) | `front + halo_cert + setup + ink_walk_direct + crc_fold` |
| `F3_firstuse_islands_h` | Compact first-use thick-excursion acquisition at `h ∈ {8, 16}` (zero `HashMap`, zero `endpoint.rs`) + thin-row forward/backward emission → `unrle` → `crc32` → `fold` | `front + setup + ink_acq + thin_emit + unrle + crc_fold` |
| `F4_hybrid_open_firstuse` | Per-block routing between `B0_open_paid` and the best `F*` arm using an `O(1)` pre-construction `Runs` predictor (plus oracle ceiling reported separately) | `front + route + selected_arm` |

Additionally, we measure the **exact per-block structural census** (all 431 blocks: `n`, `num_runs`, `thick_runs`, `literal_writes`, `donor_copies`, `long_copy_bytes`, `max_depth`, `page_probes`, `open_ns`, `f1_ns`, `f2_ns`) and the **local VM matched reference** of `island-loans-i9` (supplied-only evaluation cost) for scale calibration.

## 3. Exactness & Malformed-Input Verification (Mandatory Gate)

Every arm must pass before any timing is accepted:
1. **Wikidata parity:** All 431 blocks match `mibz2::decode` byte-for-byte (209,700,196 bytes), all 431 block CRCs match, all combined stream CRCs match, and the per-block wrapping little-endian `u64` fold matches the exact reference.
2. **Adversarial & exhaustive small-word suite:**
   - All binary words `n = 1..=12` and ternary words `n = 1..=7`, plus periodic / short-orbit blocks (`period < n`, `period | n` and `period ∤ n`),
   - Overlap hazards: `aaaaa`, `aaaabbbb`, `aaaa0aaaa0`, `aaaa` followed by every byte `0..=255`,
   - Seam-wrap & malformed `RunUnfinished` blocks (ending in `aaaa` with no count byte): must reject identically to `mibz2::rle::unrle` (`Err(ErrorKind::RunUnfinished)`), never silently accept or panic.

## 4. Measurement Contract & Decision Rules (Frozen)

- **Environment:** Local 2-vCPU Xeon VM (`x86_64`, AVX2/BMI2/PCLMULQDQ), Rust 1.99.1 `--release --locked`. All timings are explicitly labelled as **VM diagnostics**, not i9 physical measurements.
- **Protocol:** 1 warm-up round (verified byte-exact) followed by 5 interleaved paired rounds across arms, reporting median and min–max range of wall ms (and per-stage ns), plus peak per-block scratch bytes and logical memory traffic.
- **Decision rules:**
  - **ADVANCE (worthy of follow-on optimization / i9 physical qualification):** Any paid first-use arm (`F1`, `F2`, `F3`, or paid-router `F4`) achieves **≥ 5.0% reduction** in median post-scan total wall time relative to `B0_open_paid` across all 431 Wikidata blocks with peak per-block scratch `<= 1.25× B0`, OR wins by `>= 15%` on an identifiable block stratum covering `>= 20%` of decoded bytes with a net whole-corpus gain under a paid `O(1)` router.
  - **SCOPED NEGATIVE (STOP against Open):** Otherwise record the exact verdict, complete acquisition-to-delivery cost ledger, which computational obligations actually disappeared (construction passes, intermediate buffers, `unrle` passes, `HashMap`s), and the measured physical/algorithmic bottleneck that consumed the savings.

## 5. Finite Budget

- Local VM execution only; zero workstation queue submissions, zero changes to `src/`.
- Complete implementation, verification, measurement, analysis, PR integration, and clean departure before the swarm custody deadline (`2026-12-12T18:40:59Z`).
