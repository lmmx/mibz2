# Pre-Data Registration: Open-Run-Skipping Selective Partial Contraction (`decoder-composition--open-runskip-selective-hybrid`)

- **Investigation ID:** `decoder-composition--open-runskip-selective-hybrid`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanism:** `open-runskip-selective-hybrid`
- **Status:** Frozen pre-data registration (committed before implementation or timing)
- **Draws on (provenance):**
  - `frontier/atlas/products/2026-12-02-selective-partial-contraction.md` (`#2257`, Q1 1-byte fallback obstruction & explicit Open-run-skipping rescue lead)
  - `frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md` (`#2262`, `v4d_endpoint_direct7` labelled endpoint induction phase ledger & Next Lever #1)
  - `docs/notebook/2026-12-02-explore-open-limit-landscape/README.md` (`Pass1`/`Induced`/`Wire`/`Walk` 4-phase anatomy and `LIMIT = 16..32` landscape)

## 1. Research Questions

1. **Q1 (Prebuilt Rescue of `#2257` Q1 — `V1`):** Replacing `#2257`'s 1-byte-per-step fallback on skipped singleton rows of selective `top_3gram` ($\tau \in \{2, 4, 8\}$, `U_1 = 0%`) with an **exact Open-run-skipping (`OpenCells`, `L = 16`) fallback** on unified anchor domain $A_{\text{base}} = A_{\text{open}}(L) \cup I(\text{top\_3gram}) \cup \{p\}$ — does this compress `#2257`'s `17.72 M` single-byte fallback steps into multi-byte Open hops and beat shipped `ctrl_open_4lane` on prebuilt emission time `E`?
2. **Q2 (Paid Online Single-Pass Selective Width-Gated Conjugated Induction — `V2`):** Instead of building `OpenCells` and a backward trie separately, run **one** conjugated labelled interval-exchange induction pass that eliminates all thick $L$-runs (`width > L_thick`) plus reused medium $L$-runs (`tau <= width <= L_thick`) outside $I(\text{top\_3gram})$, while retaining $A_{\text{sel}} = I(\text{top\_3gram}) \cup \{p\} \cup \{\text{runs with } w < \tau\}$ as uniform Open-run-skipping anchors walked by one branch-free consumer (1-lane `flat_c32` and 4-lane sampled-anchor). Does keeping width-$<\tau$ singletons slash `v4d`'s `12.00 M` elimination steps enough to cross **paid end-to-end break-even** (`C + E + RLE1 + CRC32`) against shipped `mibz2::bwt::OpenCells`?
3. **Q3 (Paid Online Two-Stage / Post-Open Selective Contraction — `V3`):** Starting from the already-reduced `OpenCells` return map (`m ≈ 13.5 M` anchors at `L = 16` or `19.1 M` at `L = 32`, after `endpoint::induced` eliminates `80–87%` of $n$ in L2-resident scratch), apply selective contraction directly to the reduced `m`-anchor graph (testing both **V3a** selective hot-anchor / 2-step contraction on the `m`-anchor bijection and **V3b** second-stage selective contraction toward `I(top_3gram)` on surviving Open bands). Charge the full paid pipeline (`Stage 1 + Stage 2 + emission + RLE1 + CRC32` and peak memory) against shipped `OpenCells`.

## 2. Exact Input, Control, and Output Contract

- **Safety:** `#![forbid(unsafe_code)]`, zero new external dependencies beyond path dependency `mibz2 = { path = "../../.." }`, zero edits to `src/`, root `Cargo.toml`, or `frontier/atlas/catalog.json`.
- **Input:** Pre-extracted BWT block records `(records: Vec<u16>, counts: [u32; 256], orig_ptr: u32, expected_crc: u32, expected_decoded_len: usize)` produced by verbatim `mibz2` block decoding. Every candidate and control consumes the identical `(records, counts, orig_ptr)` and produces verified decoded bytes (BWT inverse -> `mibz2::rle::unrle_in_place` -> `mibz2::crc::crc32_chunk` matching `expected_crc`).
- **Pinned Production Control (`ctrl_open_prod`):** Verbatim shipped `mibz2::bwt::OpenCells` (`invert_runs`) + `mibz2::rle::unrle_in_place` + `mibz2::crc::crc32_chunk`.
- **Diagnostic Controls:**
  - `ctrl_open_core`: standalone instrumented `OpenCells` (`L = 16` and `L = 32`) matching `src/open.rs` to separate `Pass1`, `Induced`, `Wire`, `Walk (4-lane)`, and `RLE1+CRC`.
  - `ctrl_complete_top3`: exact complete `top_3gram_flat_c32` ($\tau = 1$) consumer/constructor reference (upper prebuilt consumer ceiling).
- **Corpora (SHA-256 verified before running; frozen train/held-out split matching `#2109/#2132/#2257/#2262`):**
  - `wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `233` Open-admitted blocks):
    - **Train (`[0..117]`, `117` blocks):** used for Stage 1 structural census and Stage 2 variant tuning/selection.
    - **Held-out (`[117..233]`, `116` blocks, `104,398,845` B):** untouched until Stage 3 confirmation.
  - **Deterministic Guard Corpora (exact same seeds/shapes as `#2132/#2262`):**
    - `guard_runs`: `8 × 200,000` B run-dominated blocks;
    - `guard_random`: `8 × 100,000` B high-entropy blocks;
    - `guard_text`: `8 × 40,000` B synthetic JSON-like text blocks.

## 3. Measurement, Build, Placement, and Cache Controls

- **Hardware:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2; local diagnostic only, NOT physical i9-10900K).
- **Placement & Timing:** Pinned single core (`taskset -c 0`). Record both nanosecond thread CPU time (`/proc/thread-self/schedstat` field 0) and monotonic wall time side-by-side in every raw per-repeat TSV, plus exact persistent structure bytes, peak scratch bytes, and process `VmHWM`.
- **Build & Cache Matrix (`4` cells for Stage 3 confirmation):**
  - Builds: **Default x86-64** (`RUSTFLAGS=""`) and **JCC-32B aligned** (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`).
  - Cache states: **WARM** and **COLD64M** (explicit `64 MiB` L3-evicting read/write sweep before each arm execution).
- **Repeats & Validity:** `n = 7` interleaved rotating rounds per cell. A cell is **VALID** iff `cpu_spread = max / min <= 1.25` on the pinned control arm (`ctrl_open_prod` / `ctrl_open_core`). At most one retry per `VOID` cell; all `VOID` attempts are retained append-only.

## 4. Frozen Decision Rules

- **Rule 0 (Exactness & Contract Validation — mandatory PASS):**
  - `0` failures on exhaustive small-BWT tests (`n = 1..=6`, binary/ternary, all `orig_ptr`, multi-cycle/periodic orbits) and invalid-contract rejection tests;
  - `100%` byte-for-byte identity against `mibz2::bwt::Segmented::invert_runs` (BWT inverse) and verbatim `mibz2` decoded output + `expected_crc` on `233/233` Wikidata Open blocks and `24/24` guard blocks.
- **Rule 1 (Q1 Prebuilt Rescue of `#2257` Q1):**
  - **PASS** iff on held-out `wikidata[117..233]`, a selective `V1` variant ($\tau \ge 2$, `U_1 = 0%`) achieves `E(V1) <= 0.85 * E(ctrl_open_core)` with zero repeat overlap in `>= 3/4` VALID cells and `<= 1.00x` in all VALID cells.
  - Otherwise **SCOPED OBSTRUCTION** with exact visit, fallback-hop, cache, and branch attribution.
- **Rule 2 (Q2/Q3 Paid End-to-End Decoder Composition):**
  - **PASS** iff on held-out `wikidata[117..233]`, a paid online variant (`V2` or `V3`) achieves:
    1. `Total(C + E + RLE1 + CRC32) <= 0.95 * Total(ctrl_open_prod)` with zero repeat overlap in `>= 3/4` VALID cells and `<= 1.00x` in all VALID cells;
    2. Peak per-block memory (`persistent + scratch`) `<= 2.0x` `ctrl_open_prod` (with honest accounting against the i9 8W `<= 1.01x` RSS invariant);
    3. Guard overhead `<= +5.0%` on `guard_runs` and `guard_random`, and no catastrophic `> 2.0x` blowup on `guard_text`.
  - Otherwise **SCOPED OBSTRUCTION** (or **PARTIAL** if `C+E` improves over `v4d` without crossing `0.95x ctrl_open_prod`), retaining full phase-by-phase cost accounting and the smallest falsified/surviving mechanism.

## 5. Finite Budget & Stop Discipline

- **Effort budget:** Single bounded session (`<= 90 minutes` active work, hard stop before `16:40Z` to allow PR/CI/merge/departure ahead of the `16:52Z` custody deadline).
- **Compute budget:** Local VM CPU only; zero workstation queue spend, zero new claims or PRs per variant.
- **Variant discipline:** Append-only log (`LOG.md`) recording each variant's mechanism and smallest falsifier before timing, preserving all negative/null/VOID measurements.
