# Backward-LF `OpenCells` (`OpenLF`): Eliminating `OutQ16` via Sequential L-Order Edge Wiring and Right-Aligned 4-Lane Backward Walk

- **Investigation:** `decoder-composition--open-lf-seq-wire`
- **Entry programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `lf-orientation-seq-edge-wiring`, `backward-ra-4lane-open-walk`
- **Pinned baseline (`origin/master`):** `f9113c954811e66c2ed2142f51a298cb6a5c780b`
- **Safety:** `#![forbid(unsafe_code)]` across the entire probe crate; zero edits to `src/`, root `Cargo.toml`, or workstation queue files.

## Frozen Question & Hypothesis (Frozen Before Data)

On `origin/master`, `OpenCells` construction + 4-lane walk accounts for `~60.3%` of total Wikidata decoder instructions (`11.32 / 18.75 Ir/B`), with **`Pass1` (`maximal` + `OutQ16`) alone taking `5.01 Ir/B` (`37.5%` of `Open`)** plus `out.resize(n + 16, 0)` zero-fill (`~0.88 Ir/B` on runt-interleaved 1T streams) and `Wire` (`0.45 Ir/B`).

**Why `OutQ16` exists:** shipped `OpenCells` wires its retained-row automaton in the **forward (`FL`)** direction (`edges[dest] = (code << bits) | j`), where `j` arrives in L-order (`0..m`) and `dest` is known only after `endpoint::induced` computes the thick-strip return bands. To avoid random scatter into `edges[dest]` during Pass 2, Pass 1 scatters every retained row's rank into 256 byte queues in `out` (`OutQ16`, writing 32 bytes per thin run), then `wire_fwd_edges` reads those queues back and scatters `edges[dest]`.

**Architectural hypothesis (`OpenLF`):**
Reversing `OpenCells`'s retained-row permutation from `FL` to its exact inverse **`LF`** (`edges_lf[j] = (code << bits) | dest`) eliminates the inversion step completely:
1. **Pass 1 (count + thick strips only):** No `OutQ16`, no `out.resize(n + 16, 0)` zero-fill, no `Spill` (`next`, `ovf`, `cuts`, `heads`, `tails`, `fill`). Optionally records a compact sequential `thin_runs` stream (`(byte << 8) | width`) in L2-resident memory (`~124 KiB/block`).
2. **Stage 2 (`endpoint::induced`):** Computes the exact same `bands`, storing short words **right-aligned** in `inline_ra[code][16 - len .. 16]` in normal forward byte order (zero per-byte reversal!).
3. **Stage 3 (`wire_lf_edges` — 100% sequential linear write):** Maintains a 3 KiB L1d-resident cursor table (`cur_band[256]`, `cur_rem[256]`, `cur_val[256]`) and writes `edges_lf[0..m]` strictly sequentially in L-order (`edges_lf[j + k] = v + k`).
4. **Stage 4 (`lanes_lf::walk` — 4-lane right-aligned backward bounded-slab walk):** Walks `edges_lf` from 16 sampled anchors across 4 lanes (`4 * 4 KiB` slabs, `<= 80 KiB` bounded arena, matching shipped `lanes.rs`), writing short words right-to-left via a single fixed 16-byte copy `slab[o - 16 .. o].copy_from_slice(&inline_ra[code])` with zero byte reversal, then permutes full chunks and inserts segment head-tails in one in-place backward pass (`dst >= src` invariant).
5. **Cross-stage compositions unlocked by removing `OutQ16`:**
   - **OutQ16-free `LIMIT = 24 / 32` + compact SoA `endpoint::induced`:** Removing `OutQ16` removes its hardcoded `w <= 16` `push_slow` cliff natively, unlocking `LIMIT = 24..32` (`-39%` `Induced` Ir) alongside unpacked SoA links (`-19%` `Induced` Ir) with bounded scratch.
   - **Fused `MTF/RLE2 -> OpenLF Pass 1`:** With `OutQ16`'s register-heavy state gone, fusing MTF+RLE2 directly into `OpenLF` Pass 1 eliminates `runs: Vec<u16>` (`CAP = 127`) write/reread materialization across the `runs -> open` stage boundary.

## Frozen Arms, Controls, Exactness Contract & Decision Rule

### Controls & Arms (all `#![forbid(unsafe_code)]`, measured in one binary)
- **`Ctrl` (verbatim shipped control):** Exact `OpenCells` (`OutQ16` + `endpoint::induced` + `wire_fwd_edges` + 4-lane `lanes::walk`), plus full-worker control (`mibz2::runs::front` + `Ctrl` + `rle::unrle_in_place` + `crc32`).
- **`A1` (`OpenLF` pure, `LIMIT=16`, re-read `records`):** Pure `FL -> LF` orientation flip; zero `OutQ16`, zero `out` zero-fill, `wire_lf_edges` re-reads `records`.
- **`A2` (`OpenLF` + compact `thin_runs`):** Pass 1 emits pre-merged, `p`-split thin runs `(a << 8) | w` into `out` (zero extra RSS); `wire_lf_edges` streams directly from `thin_runs` into `edges_lf[0..m]`.
- **`A3` (`OpenLF` + `OutQ16`-free `LIMIT=24/32` + compact SoA `Induced`):** Composes `A2` with `LIMIT ∈ {16, 24, 32}` (and calibrated `Cap::dense`) plus unpacked `u16` SoA links in `endpoint::induced` (sized to `nodes_most(ns)`).
- **`A4` (Full cross-stage composition: fused `MTF/RLE2 -> OpenLF Pass 1` + `A3` + `RLE1+CRC`):** Decodes directly from scanned `block::Symbols` through fused MTF+Pass1 -> `Induced_ra` -> `wire_lf_seq` -> `lanes_lf::walk` -> `RLE1+CRC`, compared head-to-head against shipped `runs::front` + `OpenCells` + `RLE1+CRC` on identical `Symbols` streams.

### Frozen Exactness & Safety Gate (Rule 1 — mandatory before any performance claim)
1. **Exhaustive finite columns:** Byte-identical to plain inverse BWT on all $2^n$ binary columns ($n = 1..=8$) and all $3^n$ ternary columns ($n = 1..=5$) across every mark $p \in [0, n)$ and limits $\{1, 2, 3, 4, 16\}$.
2. **Edge-case & adversarial suite:** Periodic / multi-cycle / short-cycle columns, single-byte blocks, `mark` inside thick strip, `m ∈ {255, 256, 257, 65535, 65536}`, wide-node fallback (`ns > 21,844`), `LONG` words (`> 16` and `> 4096` bytes), corrupt/truncated/CRC-bad streams matching `mibz2::decode_block` `ErrorKind`.
3. **Real-corpus parity:** 100% SHA-256 and byte-for-byte parity against `mibz2::decode_block::<OpenCells>` (and `bz2` reference) across all blocks of deterministic Open-regime corpora (`open_low_rn`, `open_mid_rn`, `open_dense_rn`, `open_low_rn_runts`) and non-Open `text` fallback guard.

### Frozen Performance & Memory Decision Rule (Rule 2)
- **Measurement:**
  1. Deterministic Valgrind Callgrind (`Ir`, i9-matched `32 KiB 8-way L1d`, `256 KiB 4-way L2`, `2 MiB 16-way L3`) broken down by stage (`MTF`, `Pass1`, `Induced`, `Wire`, `Walk`, `RLE1+CRC`, `memset/memcpy`).
  2. Paired interleaved nanosecond wall timings (`n = 11` rounds, pinned CPU 0) on **both** `default` and `JCC-32B` (`-x86-align-branch-boundary=32 -x86-align-branch=fused+jcc+jmp`) release builds, in **both** `WARM` and `64 MiB L3-COLD` regimes, reporting median ratio, 95% bootstrap CI, and win count.
  3. Exact per-worker peak scratch bytes and process `VmHWM`.
- **PASS (promising adoption candidate):** Rule 1 exactness 100% PASS, AND on Open-regime primary fixtures (`open_low_rn`, `open_mid_rn`):
  - Paid total `Open` (`A1`/`A2`/`A3`) or full-worker (`A4`) achieves **disjointly faster** paired wall (`CI_hi < 0.95`, i.e., `>= 5%` speedup) across BOTH `default` and `JCC-32B` builds in `WARM` and `COLD64M`, corroborated by `>= 10%` deterministic Callgrind `Ir` reduction, AND
  - Tracked per-worker peak scratch `<= 1.00x` shipped `Ctrl` (or `<= +48 KiB/worker` for `LIMIT = 24..32` matching the `<= 1.01x` 8W RSS invariant) with zero L3 cliff (`2 MiB L3 DLmr <= 1.02x Ctrl`).
- **STOP / SCOPED OBSTRUCTION:** If an arm fails Rule 1 (must fix or discard) or fails to beat `Ctrl` after pricing its bottleneck stage (`CI_hi >= 1.00` or `Ir >= Ctrl` or memory cliff), record the exact causal mechanism and either pivot to a distinct rescue within budget or conclude with a scoped obstruction.

### Finite Budget
- Effort cap: `<= 2.5` wall hours (lease `4 h`, hard stop before `2026-12-02T20:45Z`).
- At most 5 architectural arms (`A1`–`A5`) within this single investigation; zero production `src/` edits or workstation queue entries.

## Append-Only Investigation Log

*(Measurements appended below after code, exactness checks, and runs complete.)*
