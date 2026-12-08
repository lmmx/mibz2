# Pre-Data Registration: `decoder-composition--adaptive-limit-slab-stitch-open`

- **Programme:** `decoder-composition`
- **Investigation ID:** `decoder-composition--adaptive-limit-slab-stitch-open`
- **Mechanisms:** `per-byte-adaptive-open-limit`, `unpermuted-slab-rle1-crc-assembly`
- **Base `origin/master`:** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Draws on (provenance only):**
  - `research/composition-probes/wide-overlaid-pipelined-open/REPORT.md@6a73ae9697d801135c444e661de3f4f6cc1530ec`
  - `research/composition-probes/residual-visit-contraction/findings.tsv@6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Scope:** Standalone `#![forbid(unsafe_code)]` probe crate under `research/composition-probes/adaptive-limit-slab-stitch-open/`. Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

---

## 1. Question

On canonical `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 B decoded; 117 train / 116 held-out Open blocks) and 6 `ab gen --scale 4` guard corpora (`text`, `runs`, `records`, `random`, `pattern`, `onebyte`), building directly atop `#2360`'s `#![forbid(unsafe_code)]` chunk-streamed `V2b_L16_S8_E2a_W4` pipeline (`Slot4` `OutQ16` + zero-heap `OverlaidAos6` endpoint induction + `W4` 4-lane bounded-slab walk):

1. **Mechanism M1 (`per-byte-adaptive-open-limit`):** Now that `OverlaidAos6` (`E2a`) cuts `Induced` by `-17.5%..-21.0%` and `wide-overlaid-pipelined-open` proved `LIMIT > 16` regresses by inflating `Walk` L2 misses, can **sub-16 uniform `LIMIT`** (`L in {4, 6, 8, 10, 12, 14, 16}`) or **zero-extra-pass online per-byte adaptive `LIMIT[c] <= 16`** (derived solely from the chunk-0 `V2MaximalSink` prefix already scanned in `StreamOpenSink::ProbePrefix`, with zero hardcoded byte identities) shrink retained rows `m` and `edges[m]` L2 footprint enough to cut paid end-to-end `C + E`?
2. **Mechanism M2 (`unpermuted-slab-rle1-crc-assembly`):** Can stopping `lanes::walk` immediately after tracing `cycle_segs[0..num_cycle]`—leaving `4 KiB` flushed slabs unpermuted in `bwt_out` and `< 4 KiB` tails in `arena.tails` (eliminating both full-block `copy_within` passes: chunk permutation and backward tail shift, plus `arena.order`/`arena.visited`)—and streaming each segment's slices in cycle order (including exact periodic `repeat` when `cycle_bytes < n`) directly into `out` via an exact boundary-bridged `RLE1 + CRC32` assembler calling `mibz2::rle::unrle` (AVX2) and `mibz2::crc::update_with` (PCLMULQDQ) on each L1d/L2-hot `4 KiB` slice cut total paid `Ir`, L2/L3 write misses, and steal-free CPU at `#![forbid(unsafe_code)]` and `<= 1.01x` heap?
3. **Composition (`M1 + M2`):** Do M1 and M2 compose additively against both shipped `mibz2` (`OpenCells`) and matched `V2b_L16_S8_E2a_W4` (`C1_v2b`)?

---

## 2. Corpus Split & Controls (Frozen Pre-Data)

- **Train split (`wiki_train`):** Canonical `wikidata.bz2` windows `w00..w05` (`6` concatenated streams, ~105 MB decoded). Used exclusively for Stage 1 census, `L` Pareto sweep, and `L[c]` rule selection.
- **Held-out split (`wiki_heldout`):** Canonical `wikidata.bz2` windows `w06..w11` (`6` concatenated streams, ~104 MB decoded). Never inspected for tuning; used only for Stage 3 frozen confirmation and Callgrind dissection.
- **Full canonical stream (`wikidata_full`):** All 12 windows `w00..w11` (`82f65ace...`, 431 blocks, 209,700,196 B decoded).
- **Guard panel (`ab gen --scale 4`):** `text.bz2`, `runs.bz2`, `records.bz2`, `random.bz2`, `pattern.bz2`, `onebyte.bz2`.
- **Controls:**
  - `C0_ship`: shipped `mibz2::decode_with::<OpenCells>` (unfused `Vec<u16>` + `Runs` + `OpenCells` + `unrle` + `crc32`).
  - `C1_v2b`: matched `#2360` `V2b_L16_S8_E2a_W4` (`StreamOpenSink` + `Slot4` `L=16` + `OverlaidAos6` + `W4` with shipped in-place chunk permutation & backward tail shift + `rle::unrle` + `crc::crc32`).

---

## 3. Frozen Decision Rules (Immutable — RULES C2)

### Rule 0 — Exactness, Safety, and Memory (Hard Gate)
1. `#![forbid(unsafe_code)]` on every module in this crate; `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, and `cargo test --release` pass with 0 warnings/failures.
2. Dedicated unit tests verify:
   - `SliceRleCrcAssembler` exact parity against `mibz2::rle::unrle` + `mibz2::crc::crc32` across exhaustive split offsets (`1..=64`, `4093..=4096`), 4-byte/5-byte/259-byte runs straddling slice boundaries, solid-run slices, periodic `cycle_bytes < n` repeats, and `ErrorKind::RunUnfinished` parity.
   - Arbitrary per-byte `limit: [u8; 256]` (including `0, 1, 2, 4, 8, 16`, marked row inside thick strip, non-injective `seq_to_unseq`, multicycle/periodic blocks, chimeric fallback).
   - 13/13 malformed `ErrorKind` parity vs `mibz2::decode`.
3. Bit-exact decoded SHA-256 parity across all 431 canonical `wikidata.bz2` blocks and all 6 guard corpora for every arm in both `default` and `JCC-32B` release builds.
4. Peak per-worker kernel heap (`open` + `lanes` arena) `<= 1.01x C1_v2b`; zero extra persistent full-block staging buffer beyond existing `bwt_out` + `out`.

### Rule 1 — Deterministic Callgrind Dissection (`wiki_heldout`, L1d 32K / L2 256K / L3 2M)
- **M2 PASS:** reduces `256 KiB L2 DLmw` or `2 MiB L3 DLmw` by `>= 15%` AND reduces total end-to-end `Ir` by `>= 1.5%` vs `C1_v2b`, with `2 MiB L3 DLmr <= 1.02x C1_v2b`.
- **M1 PASS:** best frozen sub-16 uniform `L` or online `L[c]` reduces total end-to-end `Ir` by `>= 2.0%` OR `256 KiB L2 DLmr` by `>= 5.0%` vs `C1_v2b`, with `2 MiB L3 DLmr <= 1.03x C1_v2b`.

### Rule 2 — Paid 1T Steal-Free CPU Confirmation (`wiki_heldout` & `wikidata_full`)
Measured with pinned single-core `CLOCK_THREAD_CPUTIME_ID`, `n = 11` interleaved rotating rounds (`IQR/med <= 0.08` = `VALID`), across two release builds (`default`: `-C opt-level=3 -C codegen-units=1 -C target-cpu=native`; `jcc32`: `+ -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) and two cache regimes (`WARM` and `COLD64M` 64 MiB L3 flush):
- **PASS:** paired median ratio vs `C1_v2b` `<= 0.975` (`95%` bootstrap CI upper `< 1.000`, `>= 9/11` wins) in `jcc32 COLD64M` (`VALID`) AND `<= 0.990` in `default COLD64M` (`VALID`), while beating `C0_ship` by `<= 0.85x`.
- **PARTIAL PASS:** CI upper `< 1.000` vs `C1_v2b` in at least one `COLD64M` (`VALID`) build with `<= 1.010` in the other, OR one mechanism passes while the other is a clean scoped obstruction.
- **SCOPED OBSTRUCTION:** fails to beat `C1_v2b` on paid CPU; preserve exact stage-level dissection and raw evidence.

### Rule 3 — Guard Corpora (`n = 7`, `default` & `jcc32`, `COLD64M`)
- Every arm must stay `<= 1.030x C1_v2b` on all 6 guard corpora (`text`, `runs`, `records`, `random`, `pattern`, `onebyte`).

---

## 4. Finite Budget

- At most 2 implementation/rescue iterations (Stage 1 train-set census & M1/M2 prototype -> Stage 2 Callgrind-guided rescue if justified -> Stage 3 frozen held-out & guard confirmation).
- Wall-clock budget: `<= 60` minutes total; zero workstation runs; zero external spend.
