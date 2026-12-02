# Frozen Pre-Data Pricing Protocol: First Matched Production `OpenCells` `C0/E0/E/g` Cell for `top_3gram_flat_c32_1lane`

- **Claim:** `permutation-atlas-valuation`
- **Status:** Frozen before any implementation or timing data is collected.
- **Default baseline SHA:** `edadb7ed898569fe1a6450864fa96a06fa1a3696` (`origin/master`)
- **Performance-input fingerprint:** `a3608a9babf26a8bebe07d3f11048afc05b7ae1665c9303965333878dfdeac4e`
- **Target product:** `top-3gram-flat-c32-1lane` (prebuilt witness `da562928:frontier/atlas/products/2026-12-01-kgram-flat-frontier.md`; first exact online constructor baseline `bab8ae27:frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md`).
- **Scope boundary:** Standalone valuation diagnostic under `research/permutation-valuation-probes/2026-12-02-opencells-price/` (`#![forbid(unsafe_code)]`, zero edits to `src/`, root `Cargo.toml`, or `bench/workstation-queue.txt`). Produces an unreviewed candidate pricing receipt and raw per-repeat TSVs for independent review; does **not** self-attest `reviewed: true` inside `frontier/atlas/catalog.json` in the same PR, and does **not** alter decoder acceptance or release gates.

## 1. Corpus, Population, and Route

- **Canonical corpus:** `wikidata.bz2` rebuilt deterministically from `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`), verified exact SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`431` blocks).
- **Exact held-out population:** Filter the `431` scanned blocks to the `233` primary `Open`-admitted blocks (`1/64 <= r/n < 0.21`), then take the frozen held-out last `116` blocks (`wikidata[117..233]`, total decoded length `104,398,845` B) — matching `#992`, `#2060`, `#2098`, `#2109`, and `#2132`.
- **Valid 116-block `.bz2` stream (`heldout116.bz2`):** Repack the exact raw compressed bit spans of those `116` held-out blocks into one valid `BZh9` stream (with `mibz2::combine` combined CRC) in memory so `mibz2::decode_with::<mibz2::bwt::OpenCells>(&heldout116_bz2, Kernels::detect())` decodes the exact `116` blocks synchronously on one thread with zero background scanner thread contention.

## 2. Measured Arms and Exact Quantities

All timed arms execute single-threaded on one pinned core (`taskset -c 0`) in one interleaved, order-reversed 7-repeat harness (`WARM` and `EVICT64` 64 MiB eviction sweep), built in both baseline x86-64 (`--release`) and native (`RUSTFLAGS="-C target-cpu=native" --release`), with `mibz2` pinned to `edadb7ed898569fe1a6450864fa96a06fa1a3696`:

1. **`prod_stream_open`** (`mibz2::decode_with::<mibz2::bwt::OpenCells>` with `--features ideal-construction`, `Mode::Real`):
   - Whole-decode synchronous wall time `T_total` (ms) over `heldout116.bz2` (`104,398,845` B).
   - Production `OpenCells` phase counters via `mibz2::ideal::construction::take_phase_stats()`:
     - `C0_stream = construct_admitted_ns / 1e6` ms
     - `E0_stream = walk_ns / 1e6` ms (`walk_lanes_ns` + `walk_fallback_ns`)
   - Hard counter invariants on every repeat: `construct_admitted == 116`, `construct_refused == 0`, `walk_lanes + walk_fallback == 116`.
2. **`prod_block_open`** (`<mibz2::bwt::OpenCells as mibz2::bwt::InverseBwt>::invert_runs` directly on the pre-parsed `&[u16]` run records of the `116` held-out blocks, reusing one `out: Vec<u8>` buffer):
   - Directly matches the per-block memory/input boundary of the prebuilt and online `top_3gram_flat_c32_1lane` arms while executing the **exact production `mibz2::bwt::OpenCells` (`construct_capped` + `lanes::walk`/`walk_slices`)**!
   - Records `C0_block = construct_admitted_ns / 1e6` ms, `E0_block = walk_ns / 1e6` ms (`walk_lanes_ns`, `walk_fallback_ns`), and outer loop wall time `CE0_block_wall` (ms) so instrumentation/dispatch overhead is directly visible.
   - Hard counter invariants on every repeat: `construct_admitted == 116`, `construct_refused == 0`, `walk_lanes + walk_fallback == 116`.
3. **`prebuilt_top3gram_flat_c32_1lane`** (exact prebuilt `FlatSpan` + `consume_flat_c32_1lane`, zero-`memcpy` 32B chunk loop, reused `out: Vec<u8>`):
   - Prebuilt consumer time `E` (ms) and exact logical `persistent_bytes` (`struct_B + dict_B`).
4. **`online_top3gram_flat_c32_v2`** (exact online `v2_back_trie_mlp4` constructor + `consume_flat_c32_1lane` consumer on the same `&[u16]` run records, reused `ConstructScratch` + `out: Vec<u8>`):
   - Online `C_online` (ms), `E_online` (ms), per-repeat `CE_online = C_online + E_online` (ms), exact `persistent_bytes` and tracked `peak_bytes` (note: `bab8ae27` recorded `guard_runs` FAIL at `+6.5..+8.9%`, so `guards = false` for `v2_back_trie_mlp4` until fixed).

## 3. Instrumentation Overhead Control (Default Features vs `ideal-construction`)

Compile a matched **uninstrumented** binary from the exact same source without `--features ideal-construction` (default `mibz2` features only) and run an interleaved 7-repeat comparison of `prod_stream_open` (`T_total_uninst` vs `T_total_inst`) and `prod_block_open` (`CE0_block_uninst` vs `CE0_block_inst`). Report the exact percentage difference; if instrumentation overhead exceeds `3%` of `C0 + E0`, disclose it as a caveat and charge it honestly.

## 4. Frozen Additive Pricing Formula and Required Saving `g`

- **Primary `C0`, `E0` basis:** `prod_block_open` (`C0 = median(C0_block)`, `E0 = median(E0_block)`), cross-checked directly against `prod_stream_open` (`C0_stream`, `E0_stream`, `CE0_block_wall`). Both per-block and whole-stream `C0`/`E0` medians are reported side by side.
- **Required saving `g`:** Frozen to `g = 0.02 * median(T_total_uninst)` (`2%` of matched synchronous single-worker whole-decode wall time on the `116` held-out blocks; a `5%` sensitivity `0.05 * T_total` is also tabulated for transparency).
- **Conditional additive constructor budget:**
  $$C_{\max} = C_0 + E_0 - E_{\text{prebuilt}} - g$$
  Strictly a conditional additive single-thread VM room, never a parallel wall prediction or adoption certificate.

## 5. Exactness and Contention Validity Gates

- **Exactness gate (mandatory before any timing):**
  1. `heldout116.bz2` decoded via `mibz2::decode_with::<OpenCells>` matches `bzip2 -dc` / per-block `mibz2::bwt::walk` byte-for-byte (`104,398,845` B, exact SHA-256 recorded).
  2. Every one of the `116` held-out blocks is verified byte-identical to `mibz2::bwt::walk` across `prod_block_open`, `prebuilt_top3gram_flat_c32_1lane`, and `online_top3gram_flat_c32_v2` (with `0xA5` output buffer poison prefill).
- **Contention validity gate:** For each `(build, regime)` cell (`baseline`/`native` × `WARM`/`EVICT64`), a cell is **`VALID`** iff `max / min <= 1.25` on **both** `prod_block_open` `C0 + E0` and `prod_stream_open` `T_total`. Any cell failing `<= 1.25` is marked **`VOID`** and preserved verbatim; never fabricate or cherry-pick a clean price from a `VOID` cell.
- **No silent retuning or self-review:** Preserve all raw per-repeat TSVs, environment metadata (`lscpu`, `loadavg`, `rustc --version`), and binary SHA-256 digests. Do not set `reviewed: true` in `frontier/atlas/catalog.json` for these newly collected measurements inside the same PR.
