# Physical i9 Qualification: Live-Page RLE1/CRC Projection (`project`) on Direct Placement

**Investigation:** `decoder-composition--project-rle1-crc-direct-i9`
**Registered recipe:** [`bench/cooperative/bench-project-rle1-crc-direct-i9.json`](../../../bench/cooperative/bench-project-rle1-crc-direct-i9.json)
**Purpose:** `transfer-confirmation` (one bounded 2,400 s cooperative i9 comparison; no production adoption authority)
**Prior research provenance:** Separate physical qualification of the `#3503` `project` construction (`research/composition-probes/flat-outq-wide-spell-lifetime/`), which replicated `-7.0%` API (`0.9302 [0.8761, 0.9877]` and `0.9287 [0.8831, 0.9766]`, 6/8 wins in both, `-7.2%` CPU, `-13%..-18%` Sys, `-8 MiB` RSS, Callgrind `-11.92% Ir` / `-19.77% Dw`) over `0.5.31` stock in two independent exclusive-lock VM grids. Preserves `#3503`'s withdrawn historical lent plan and invalidated December 16 timing grid untouched.

## 1. Scientific Question

On the physical 10-core i9-10900K, under the complete contiguous public Rust API `mibz2::decode_parallel(&data, 10)` returning a fresh `Vec<u8>` (838,800,784 output bytes on `wikidata-x4.concat`, unrestricted 10 threads):

1. Does `#3503`'s `project` construction (flat OutQ + ordered regword endpoint reduction + wide-bitmask spelling + direct-placement raw buffer lifetime separation + read-only 8 KiB live-page RLE1/CRC projection) deliver a confirmed physical i9 speedup over **released `0.5.31` direct placement** (`stock`, `020a96d397ab`)?
2. How does `project` perform head-to-head against the **shipped `#3491` production mechanism** (`prod3491`, `#3577` at `631ac4bf1da8`, direct-page spelling + fused CLMUL RLE1+CRC settlement, 5.245 GB/s)?
3. How much of `project`'s physical effect comes from each separable layer without running an expensive factorial grid?

## 2. Matched Five-Arm Telescoping Design

All three external binaries are built from `git archive HEAD` under identical `cargo build --release --locked --example ab` flags (`opt-level=3`, `lto="fat"`, `codegen-units=1`, default `out-scratch-flat` feature), sharing one Cargo target directory during cold compilation:

| Arm | Binary | Exact `src/` tree | Mechanism active |
|---|---|---|---|
| `stock` | `stock-child` | Released `v0.5.31` (`020a96d397ab`, SHA-256 `7a2b91f9…11a3`) | Unmodified `0.5.31` direct contiguous placement |
| `prod3491` | `prod3491-child` | Unmodified `HEAD` (`#3577`, `631ac4bf1da8`) | Shipped direct-page spelling + fused CLMUL RLE1+CRC settlement |
| `carried` | `project-child` (`mode=0`) | `v0.5.31` + `candidate-0531.patch` | `C1` (1-pass flat OutQ) + `C2` (`ord_regw_pre`) + `E_WIDE` (`W_SPELL_V4`) + `B_pooled`; late `rle::plan` + late CRC |
| `lifetime` | `project-child` (`mode=1`) | `v0.5.31` + `candidate-0531.patch` | `carried` + `placed::contiguous::Buffer::select(n <= 4096)` direct raw buffer lifetime separation |
| `project` | `project-child` (`mode=2`) | `v0.5.31` + `candidate-0531.patch` | `lifetime` + read-only 8 KiB OSF page RLE1/CRC projection (`project.rs`) into `placed::contiguous` |

### Attributable Contrasts (All Six Reported on `api_s`, `wall`, `cpu`, `rss_kb`)

- `project / stock` — standalone gain over released `0.5.31` direct placement.
- `project / prod3491` — direct head-to-head against shipped `#3491` production mechanism (`#3577`).
- `carried / stock` — combined effect of `C1` (flat OutQ) + `C2` (`ord_regw_pre`) + `E_WIDE` (`W_SPELL_V4`) on direct placement.
- `lifetime / carried` — isolated incremental effect of direct-placement raw buffer lifetime separation (`Buffer::select`).
- `project / lifetime` — isolated incremental effect of earlier read-only 8 KiB live-page RLE1/CRC projection (`project.rs`).
- `prod3491 / stock` — in-run confirmation of `#3577` over released `0.5.31` in the same paired rounds.

All earlier work (BWT/MTF/runs, `thin_est`, flat OutQ, `ord_regw_pre`, spelling, 8 KiB projection, CRC, buffer reuse, final disjoint placement, and contiguous `Vec<u8>` return) executes inside `mibz2::decode_parallel(&data, 10)` and is fully charged to `api_s`, `wall`, `cpu`, and `rss_kb`.

## 3. Measurement Grid and Budget

- **Primary cell:** `wikidata-x4.concat` (`47,419,732 B` -> `838,800,784 B`, SHA-256 `02949df2…3577bf`, FNV-1a `0bb184f44d120804`), 10 unrestricted threads (`--unpinned --settle 2 --prespin-ms 100 --sysfs-state`).
- **Guard cells:** `wikidata.bz2`, `text-x8.bz2`, `text.bz2`, `random.bz2` at 10 unrestricted threads.
- **Batches:** `2` balanced batches × `8` measured paired rounds + `1` untimed warmup (`16` paired rounds per corpus; `225` child invocations per batch).
- **Budget:** `batch_seconds = 1200`, `budget_seconds = 2400`, `investigation_budget_seconds = 2400` (`expect=40m`). Calibrated against `#3491` i9 receipts (`439 s` cached / `504 s` Batch 0 for 4 arms -> `~550 s` cached / `~660 s` Batch 0 for 5 arms, leaving `> 500 s` headroom per batch).
- **Pre-timing exactness gate:** `child.sh` executes `check-project-x4` once per cached build across all 3 binaries (`stock`, `prod3491`, `carried`, `lifetime`, `project`), checking exact input SHA-256, `838,800,784` output length, output SHA-256, and FNV-1a hash before any timed sample runs.

## 4. B5 Safety Audit (`candidate-0531.patch`)

- **New `unsafe` blocks / operations:** **Zero.** `src/open/commit/project.rs`, `src/open/commit.rs`, `src/open/out_tail_tour.rs`, `src/open/endpoint/out_scratch_flat.rs`, `src/placed/contiguous.rs`, `src/pooled.rs`, `src/open/outq.rs`, and `src/open/project_qual_tests.rs` are 100% safe Rust (`#![forbid(unsafe_code)]` on `project.rs`, `commit.rs`, and `project_qual_tests.rs`).
- **Existing `unsafe` functions touched (`src/runs.rs`):** Eight sites across existing `unsafe fn front_avx2` and `unsafe fn front_avx2_u8` (identical to `#3503/B5.md` and `#3503/runs.diff`), plus defensive hardening matching `#3577` (`631ac4bf1`) and Review `6380361424`:
  1. Clears `f.thin_valid = false` immediately at the entry of `front_avx2` and `front_avx2_u8` (beside `f.trusted = false; f.len = 0;` before any early `return None`), and clears `self.thin_valid = false` in `Runs::share_runs` (`#[cfg(feature = "ideal-mtf")]`) and `Runs::records_mut` (`#[cfg(test)]`).
  2. Requires `in_use <= 256` before setting `thin_valid = true` (defending against fabricated `eob > 257`).
  3. In both `front_avx2` and `front_avx2_u8`: zeroes `thin_est = [0; 256]` before the loop; increments `f.thin_est[c as usize] += total as u32` when `total > 16` in `long!` and `emit!` (exact same bounds as existing `cnt[c as usize]`, bounded below `u32::MAX` even before length validation); finalizes `f.thin_est[a] = cnt[a].wrapping_sub(f.thin_est[a])` and publishes `thin_valid = inj` only after validating `n`, setting `runs.len()`, and checking `seq_to_unseq` injectivity.
- **Flat OutQ bucket guard (`src/open.rs`):** Allocates `2 * thin_est[a] + 34` bytes per byte (`32 B` for `write_iota16` overshoot + `2 B` for at most one `orig_ptr` row inside a thick strip of byte `a`), falls back to `construct_first_slot8` if `used_bytes > out.len()`.
- **Read-only projection (`src/open/commit/project.rs`):** Leaves `out` bytes unmutated; delays at most 4 raw bytes across page seams; falls back cleanly to `Status::Raw` (complete `rle::plan` + ordinary placement/recovery) on short cycles (`d != n`), spelling overrun (`Status::Rebuild`), or `RunUnfinished`. Final CRC verification and error reporting remain owned by the unchanged placement worker and stream recovery path.

## 5. Frozen Decision Rule (`score.py`)

Evaluated only on a verified final bundle (`completeness == "final"`, exact registration digest, pin, roles, corpus digests, executable digests, `effort_seconds <= batch_seconds`, all whole-output sample fields `api_s`, `read_s`, `verify_s`, `wall`, `cpu`, `rss_kb` finite and `> 0`, `read_s + api_s + verify_s <= wall + 52 us`, exact output hashes, zero errors):

- **Conflict gates (`_check_arm_gates(by_file, "project")`):**
  - `WALL-CONFLICT` if primary `wikidata-x4` `project/stock` `wall` 95% CI lower bound `> 1.00`.
  - `MEMORY-CONFLICT` if primary median `rss_kb` ratio `> 1.05` or any guard median `rss_kb` ratio `> 1.10`.
  - `GUARD-CONFLICT` if any guard (`wikidata`, `text-x8`, `text`, `random`) has `api_s` or `wall` `project/stock` 95% CI lower bound `> 1.05`.
- **Verdict hierarchy:**
  1. **`ADVANCE-OVER-3491`**: primary `wikidata-x4` `api_s` has `project/stock <= 0.97` (CI hi `< 1.00`) AND `project/prod3491 <= 0.985` (CI hi `< 1.00`), with no conflict gate tripped.
  2. **`ADVANCE-STANDALONE-COMPOSE`**: primary `wikidata-x4` `api_s` has `project/stock <= 0.97` (CI hi `< 1.00`) AND at least one constituent contrast (`project/lifetime`, `lifetime/carried`, or `carried/stock`) has `api_s` CI hi `< 1.00`, with no conflict gate tripped.
  3. **`WALL-CONFLICT` / `GUARD-CONFLICT` / `MEMORY-CONFLICT`**: primary API gate cleared but a conflict gate tripped.
  4. **`HOLD`**: otherwise.

## 6. Validation & Carry Check

```sh
just validate-bench-project-rle1-crc-direct-i9
python3 -B research/composition-probes/project-rle1-crc-direct-i9/score.py --carry "$(git rev-parse HEAD)"
```
