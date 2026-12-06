# Frozen Pre-Data Registration: `decoder-composition--absorbing-multi-anchor-walk`

- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Investigation ID:** `decoder-composition--absorbing-multi-anchor-walk`
- **Session:** `8d2f9ba918cd`
- **Base `origin/master`:** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Mechanisms:** `absorbing-multi-anchor-l1-walk`, `bucket-order-l1-lean-slab-walk`
- **Draws on (provenance):**
  - `docs/notebook/2026-12-02-explore-machine-capacity/README.md@6a73ae9697d801135c444e661de3f4f6cc1530ec`
  - `docs/notebook/2026-11-28-lanes-postwalk-fusion-dissection.md@6a73ae9697d801135c444e661de3f4f6cc1530ec`
  - `research/composition-probes/wide-overlaid-pipelined-open/REPORT.md@6a73ae9697d801135c444e661de3f4f6cc1530ec`
  - `src/open/lanes.rs@6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Scope:** Standalone `#![forbid(unsafe_code)]` probe crate under `research/composition-probes/absorbing-multi-anchor-walk/`. Zero edits to root `src/`, root `Cargo.toml`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

---

## 1. Scientific Question & Quantitative Motivation

On real `wikidata.bz2` (`explore-machine-capacity`, Callgrind `callgrind_self.txt`), `OpenCells` 4-lane forward emission (`src/open/lanes.rs`, `SLAB = 4 KiB`, `ANCHORS = 16`, `<= 80 KiB/worker` Arena) spends `18.12%` of total decoder instructions (`703.9M Ir`, and a much larger share of latency-bound wall time):

- `Walk::run::<4>`: `571.3M Ir` (`81.1%` of walk steps)
- `Walk::run::<3>`: `46.5M Ir` (`6.6%` of walk steps)
- `Walk::run::<2>`: `42.7M Ir` (`6.1%` of walk steps)
- `Walk::run::<1>`: `43.5M Ir` (`6.2%` of walk steps)

Two structural penalties sit untouched inside shipped `lanes.rs`:
1. **`K < 4` straggler MLP collapse:** With `ANCHORS = 16`, expected max inter-anchor segment length is `H_16 / 16 = 21.1%` of `m`. Consequently `18.9%` of walk steps execute at reduced MLP (`K = 3, 2, 1`), representing `~36%` of equivalent latency-bound walk steps (`(46.5/3 + 42.7/2 + 43.5/1) / (571.3/4 + 46.5/3 + 42.7/2 + 43.5/1)`).
2. **50% L1d occupancy by active slabs + `O(A*f)` assembly:** Four `4 KiB` lane slabs occupy `16 KiB` of `32 KiB` L1d (4 of 8 ways on Haswell/Comet Lake), competing with `lens[]`, hot `inline16[]`, and `edges[]`. Prior slab work (`2026-11-28-lanes-postwalk-fusion-dissection.md`) only tested *enlarging* `SLAB` to `8/16 KiB` with *fewer* anchors (`8/4`), which regressed sharply. Nobody has tested the opposite direction: **shrinking `SLAB` (`2 KiB`, `1 KiB`, `512 B`) while raising `ANCHORS` (`32`, `64`, `128`, `256`)**, paired with `O(A + f)` counting-sort bucket assembly and `O(1)` modular anchor-inverse lookup, nor **dynamic absorbing multi-anchor scheduling** (tagging `A = 64..256` anchors upfront while absorbing short/early unstarted anchors in-slab so emitted segment count stays `<= MAX_SEGS` and `MAX_TAILS <= 64 KiB`).

**Question:** Can L1-lean slab sizing (`SLAB` in `{512 B, 1 KiB, 2 KiB}`), high-density static or absorbing multi-anchor scheduling (`ANCHORS` in `{32, 64, 128, 256}`), and `O(A + f)` bucket chunk assembly cut `K < 4` step share, L1d misses, isolated Walk+PostWalk wall time, and full composed end-to-end decode time (above `#2316 + V2b_L16_S8_E2a`) at `<= 80 KiB` bounded per-worker Arena and `#![forbid(unsafe_code)]`, with zero guard regressions?

---

## 2. Exact Semantics, Safety & Controls

- **Safety:** `#![forbid(unsafe_code)]` on all crate modules; `cargo clippy --all-targets -- -D warnings` clean.
- **Exactness:** Byte- and CRC32-exact output on all valid blocks (including multi-cycle periodic blocks via `repeat(n, out)` and small `m < MIN_ROWS` blocks via `emit` fallback), exact fallback on corrupt/non-bijective `edges` graphs (rho-tails, duplicate targets, out-of-bounds cycle lengths), and `13/13` malformed `.bz2` `ErrorKind` parity vs `mibz2::decode`.
- **Controls:**
  - **Isolated Walk+PostWalk control (`C0_S4K_A16`):** Verbatim shipped `src/open/lanes.rs` (`SLAB = 4096`, `ANCHORS = 16`, `O(A*f)` chunk ordering, `O(A^2)` anchor scan, `80 KiB` bounded Arena) executing on pre-constructed real `OpenCells` block snapshots (`edges`, `spelling`, `inline16`, `lens`, `n`, `mark`, `bits`) plus full `chunk_permute` + `tail_stitch`.
  - **End-to-End Composed control (`E2E_C1_V2b_S4K_A16`):** Full `.bz2 -> CRC32` `V2b_L16_S8_E2a` pipeline (`StreamOpenSink` + `Slot4` + `OverlaidAos6` at `LIMIT = 16`) using verbatim `C0_S4K_A16` walk, plus reference `E2E_C0_unfused` (shipped `mibz2::OpenCells`) and `E2E_C0_ship` (`mibz2::decode`).

---

## 3. Experimental Arms (Stage 1 Screen -> Stage 2 Rescue -> Stage 3 Confirmation)

### Stage 1: Isolated Walk+PostWalk Screen (Exact Anatomy + Callgrind + Paired CPU)
1. `C0_S4K_A16` (Control: `SLAB=4096, A=16`, verbatim `O(A*f)`, Arena `<= 80 KiB`, active L1d `16 KiB`)
2. `V0_S4K_A16_BKT` (`SLAB=4096, A=16`, `O(A+f)` bucket assembly + `O(1)` anchor inverse — isolates assembly cost)
3. `V1a_S2K_A32` (`SLAB=2048, A=32`, `O(A+f)` bucket, Arena `<= 72 KiB`, active L1d `8 KiB`)
4. `V1b_S1K_A64` (`SLAB=1024, A=64`, `O(A+f)` bucket, Arena `<= 68 KiB`, active L1d `4 KiB`)
5. `V1c_S512_A128` (`SLAB=512, A=128`, `O(A+f)` bucket, Arena `<= 66 KiB`, active L1d `2 KiB`)
6. `V1d_S1K_A32` (`SLAB=1024, A=32`, `O(A+f)` bucket, Arena `<= 36 KiB`, active L1d `4 KiB`)
7. `V1e_S2K_A64_DIAG` (`SLAB=2048, A=64`, `O(A+f)` bucket, diagnostic `136 KiB` max / `~64 KiB` avg — decouples `A=64` from `SLAB=1K`)
8. `V2a_ABS_S4K_A128_M16` (Absorbing: `SLAB=4096, A=128 tags, MAX_SEGS=16`, Arena `<= 80 KiB`)
9. `V2b_ABS_S2K_A128_M32` (Absorbing: `SLAB=2048, A=128 tags, MAX_SEGS=32`, Arena `<= 72 KiB`)
10. `V2c_ABS_S1K_A256_M64` (Absorbing: `SLAB=1024, A=256 tags, MAX_SEGS=64`, Arena `<= 68 KiB`)

### Stage 2: Diagnosis & Distinct Rescue (if Stage 1 exposes an actionable bottleneck)
Inspect per-arm `K=4/3/2/1` step fractions, `segs_emitted`, `tails_bytes`, Callgrind `Ir`/`D1mr`/`L2 DLmr`/`2M L3 DLmr`, and `objdump` disassembly of `Walk::run::<4>` and `chunk_permute`. Up to 1 targeted rescue iteration (e.g., anchor stride / placement order, absorption threshold tuning, `K=1` zero-tag tail fast-path, or `chunk_permute` optimization) recorded append-only before Stage 3 freeze.

### Stage 3: Frozen Confirmation (Isolated Walk+PostWalk + Full End-to-End Composed Pipeline)
Top surviving challenger(s) + control frozen before running:
- **Primary 4 Open corpora** (`keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn`) + **`open_dense_rn`** (dense Open band `[0.15, 0.21)`)
- **Guard 7 corpora** (`open_low_rn_runts`, `text`, `runs`, `records`, `random`, `pattern`, `onebyte`)
- **Builds:** `default` (`-C opt-level=3 -C codegen-units=1 -C target-cpu=native`) AND `jcc32` (`+ -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`)
- **Cache regimes:** `WARM` and `COLD64M` (64 MiB cache flush between every arm call)
- **Repeats:** `n = 11` rotating paired rounds on primary corpora (`n = 7` on guards), steal-free `CLOCK_THREAD_CPUTIME_ID`, reporting paired median ratio, 95% bootstrap CI, win count, and `VALID` (`IQR/med <= 0.08`) vs `VOID` tag.

---

## 4. Frozen Decision Rules

- **Rule 0 (Exactness, Safety & Memory Budget — mandatory):**
  - `#![forbid(unsafe_code)]`, `clippy -D warnings` clean.
  - 100% pass on exhaustive small permutations, multi-cycle periodic blocks, corrupt-graph fallback tests, `13/13` malformed `ErrorKind` parity, and byte/CRC32 equality across all 12 corpora × all arms.
  - Any production-eligible arm must keep peak per-worker Arena `<= 80 KiB` (`<= 1.00x` shipped `C0_S4K_A16`).
- **Rule 1 (Mechanistic & Cache Validation — Callgrind `32K L1d / 256K L2 / 2M L3`):**
  - Reduce `K < 4` walk step share by `>= 50%` relative to `C0_S4K_A16` on all 4 primary corpora.
  - Keep `2 MiB` L3 `DLmr <= 1.02x` `C0_S4K_A16` on all 4 primary corpora and total `Ir <= 1.02x` `C0_S4K_A16`.
- **Rule 2 (Paid Isolated Walk+PostWalk & Full End-to-End CPU):**
  - **Isolated Walk+PostWalk PASS:** Paired median ratio `<= 0.94` (at least `-6%` walk+postwalk CPU) with 95% CI upper `< 1.00` on `>= 3/4` primary corpora in `VALID` `JCC-32B COLD64M` (and no disjoint regression `> 1.02` in `default COLD64M`).
  - **End-to-End Composed PASS:** Paired median ratio `< 1.00` on `>= 3/4` primary corpora (with CI upper `< 1.00` on `>= 2/4`) vs `E2E_C1_V2b_S4K_A16` in `VALID` `JCC-32B COLD64M`, with zero disjoint regressions `> 1.02` in `default COLD64M`.
- **Rule 3 (Guards):**
  - No guard corpus regresses `> 1.03x` vs `E2E_C1_V2b_S4K_A16` on `VALID` `JCC-32B` or `default`.

---

## 5. Finite Effort & Compute Budget

- Maximum wall-clock budget: `75 minutes` (finishing well ahead of `2026-12-02T21:31:06Z` custody deadline).
- Maximum `3` implementation-measure rounds (Stage 1 screen, optional Stage 2 rescue, Stage 3 frozen confirmation).
- Stop early on decisive obstruction, exhausted budget, or clear confirmation; publish one append-only `REPORT.md`, `findings.tsv`, `data/MANIFEST.sha256`, and concise delta.
