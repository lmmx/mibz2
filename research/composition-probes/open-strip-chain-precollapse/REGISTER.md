# Pre-Data Registration: `decoder-composition--open-strip-chain-precollapse`

- **Investigation:** `decoder-composition--open-strip-chain-precollapse`
- **Mechanisms:** `strip-to-strip-exact-chain-precollapse`, `strip-endpoint-aligned-peel-precollapse`
- **Pinned baseline (`origin/master`):** `457d32c0b932e34f2824e72a2a30acda38edf4fe` (identical decoder source to `c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b`, Qbase merged in #3612)
- **Primary corpus:** Canonical `wikidata.bz2` (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 209,700,196 B decoded), concatenated ×4 (`838,800,784` output bytes, 932 deferred-tour programs) through the complete full-buffer Rust `mibz2::decode_parallel` call.
- **Scope & constraints:** VM-only staged copies (`/tmp/oscp-stage/*`), zero production edits in `src/`, zero `Cargo.*` edits, zero i9 spend, zero workstation queue or 0.5.33 release edits. All heavy VM builds and complete matched timing runs hold `/tmp/mibz2-antigravity-1001-heavy.lock`.

## 1. Structural Opportunity (Pre-Timing Census on All 233 Wikidata Open Blocks)

Before any timing measurement, a structural census (`strip_chain_census`, 233 Wikidata Open blocks, `n = 209,697,662`, `m = 26,567,581`) established:
- **Exact strip-to-strip matches** (`to_y == from_x && w_y == w_x`, discoverable in one $O(ns)$ two-pointer sweep over already-sorted `strips` and `image_order` with zero re-sorting and zero extra allocation): **`272,487 / 755,021` strips (`36.09%`)**.
- Collapsing exact chains $S_{i_1} \to \dots \to S_{i_k}$ into super-strips (written once onto `FlatSlice`, deleting closed cycles automatically, merging adjacent domain gaps and adjacent image gaps across deleted strips) **before building any endpoint node** removes:
  - **`-36.1%` strips** (`755,021 -> 482,534`)
  - **`-35.7%` domain gap nodes** (`544,612 -> 350,079`) and **`-40.1%` image gap nodes** (`503,341 -> 301,330`)
  - **`-37.1%` total endpoint nodes** (`1,802,974 -> 1,133,943`)
  - **`-20.4%` Rauzy elimination steps** (`2,668,970 -> 2,123,725`)
  - **`-22.0%` `FlatSlice::put` concatenations** (`1,647,746 -> 1,285,185`)
- **Multi-round endpoint-aligned peeling (`M2_FULL`, up to 64 rounds of re-sorting)** reaches `-42.6%` nodes (`1,034,400`) and `-32.3%` steps (`1,808,018`), showing that single-pass zero-sort `M1` captures **87% of the node reduction** at $O(ns)$ linear discovery cost.
- **Co-design with pre-build link skipping (`M1_L12`, `LIMIT = 12`):** Historically (`adaptive-limit-slab-stitch-open`), lowering `LIMIT` from 16 to 12 lost because nodes grew to `120.9%` and steps to `122.0%`. Composed with `M1`, `LIMIT = 12` skips **`-9.6%` of all retained links** (`-2,543,951` `OutQ16` entries, `edges` links, `chase_pages` hops, and page-tape `u16` codes) while keeping **`-25.4%` fewer endpoint nodes** (`74.6%` of stock) and **`-3.7%` fewer Rauzy steps** (`96.3%` of stock) than unchanged `Q`.

## 2. Control and Arms (All 100% Safe Rust, Separate Uninstrumented Release Binaries)

| Arm | Description | `LIMIT` | Extra heap |
|---|---|---:|---:|
| **`Q`** | Unchanged Qbase control (`457d32c0b932`) | 16 | 0 B |
| **`M1`** | `Q` + exact strip-chain precollapse in `FlatSliceElim` (uses dead tail of `edges` arena) | 16 | 0 B |
| **`P0`** | `Q` + `#3449` paired-gap (`hole_form`/`hole_reduce`/`hole_release` with hoisted `v` load), exact stock fallback | 16 | 0 B |
| **`M1P`** | `M1` exact strip-chain precollapse composed inline into `#3449` paired-gap | 16 | 0 B |
| **`M1_L12`** | `M1` exact strip-chain precollapse + pre-build link skipping (`LIMIT = 12`) | 12 | 0 B |

Every arm charges discovery, strip/chain collapse, node build, elimination, fallback, sealing, wiring, `interval_rle`, `chase_pages`, spelling, and tile CRC inside the complete `mibz2::decode_parallel` call.

## 3. Exactness, Safety, and Decision Rules (Frozen Before Timing)

### Rule 0 (Exactness & Safety — Mandatory Gate)
1. **Exhaustive oracle:** `20,908 / 20,908` binary ($n \le 8$) and ternary ($n \le 5$) column/mark/limit arrow audits pass with `0` mismatches for both `M1` and `M1P` (already verified in Python; also checked in Rust `cargo test --release --lib`).
2. **Rust library test suite:** `cargo test --release --lib` passes on `Q`, `M1`, `P0`, `M1P` with `0` failures (for `M1_L12`, all correctness/differential tests pass; any whitebox `LIMIT=16` capacity-equality test in `mux.rs` is inspected and documented).
3. **Full-corpus & malformed parity:** Byte-identical output to `mibz2::decode` on Wikidata ×4 at `W=4` and `W=1`, plus `11/11` malformed-input `ErrorKind` parity cases (`empty`, `not_bz2`, `header_only`, 3 truncations, trailing garbage, 4 bit-flips).
4. **Zero new `unsafe`:** All new code is 100% safe Rust.

### Rule 1 (Matched Timing Decision Rule — VM Diagnostic Only)
- **Measurement:** Separate uninstrumented `--release` binaries built from the same pinned tree (`stage.py`), run in `N = 9` interleaved alternating rounds (order reversed on odd rounds) under `/tmp/mibz2-antigravity-1001-heavy.lock`, on Wikidata ×4 (`838,800,784` B) at `W = 4` (primary multi-worker API + CPU) and `W = 1` (single-worker CPU attribution). Report median ratio `cand / Q`, deterministic 10,000-resample bootstrap 95% CI, win count, and `VmHWM` ratio.
- **PASS (working prototype):** Rule 0 passes 100%, `VmHWM <= 1.02x Q`, AND the arm beats `Q` with bootstrap 95% `CI_hi < 0.985` (`>= 1.5%` whole-decoder improvement) and `>= 7/9` wins on `W=4` API wall OR `W=1` CPU (and no regression `CI_lo > 1.005` on the other clock).
- **DECISIVE STOP:** If no arm achieves `CI_hi < 0.985`, run one separate instrumented 1-worker attribution pass (`Q` vs `M1` vs `M1_L12`) to measure discovery cost vs node-build/elimination/wiring/chase/spell savings, attempt at most one bounded substantive rescue if attribution reveals a concrete fixable overhead, and otherwise record a decisive stop with exact stage accounting and the smallest justified next experiment.

## 4. Finite Budget
- Effort budget: 1 session (`<= 2.5` active hours), VM-only, zero i9 spend, at most 1 initial 5-arm build+verify+matched-measurement cycle plus at most 1 bounded rescue cycle if justified by stage attribution.
