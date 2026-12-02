# Pre-Data Protocol: Inverse-Order (`LF`) Open Wiring & Right-Aligned Backward 4-Lane Slab Emission

- **Investigation:** `decoder-composition--inverse-lf-open-wiring`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `inverse-lf-open-wiring`, `right-aligned-bwd-open-lanes`
- **Base `origin/master`:** `f9113c954811e66c2ed2142f51a298cb6a5c780b`
- **Session:** `e03d09eaa835` (`antigravity`)
- **Status:** Pre-data freeze (no benchmark runs collected prior to this commit)

## 1. Research Question & Motivation

`docs/notebook/2026-12-02-explore-machine-capacity` showed that reaching 10 GB/s on Wikidata x4 (839 MB in 83.9 ms on 10 cores) is a total-work problem: shipped `v0.5.23` executes `18.75 Ir/B` (`8.9 cyc/B`) against a budget of `<= 10.3 Ir/B` (`<= 4.9 cyc/B`). `docs/notebook/2026-12-02-explore-open-limit-landscape` decomposed shipped `OpenCells` (`13.37 Ir/B` on 233 Open Wikidata blocks) into four phases:

- `Pass1` (`maximal` + `OutQ16`): **`5.01 Ir/B` (`37.5%` of Open)** — the single largest instruction consumer in the decoder, plus `out.resize(n + INLINE, 0)` zero-fill (`4.77%` of 1T decoder `Ir`; `2026-12-02-explore-open-work-anatomy`).
- `Walk` (`lanes::walk`, 4-lane forward bounded-slab emission): **`3.68 Ir/B` (`33.2%` of Open)**, latency-bound on `edges[m]` L2 misses.
- `Induced` (`endpoint::induced_with::<Narrow>`): **`3.47 Ir/B` (`25.9%` of Open)**.
- `Wire` (`wire_fwd_edges`, reading `OutQ16` into `edges`): **`0.45 Ir/B` (`3.3%` of Open)**.

**Why `OutQ16` exists today:** Shipped `OpenCells` wires forward `FL` edges:
$$\text{edges}_{\text{fwd}}[\Phi(z)] = (\text{code}(z) \ll \text{bits}) \mid \pi_{\text{ret}}^{-1}(z)$$
where $\pi_{\text{ret}}: [0, m) \to [0, m)$ is the stable $L \to F$ counting-sort bijection on the $m$ retained thin rows, and $\Phi: [0, m) \to [0, m)$ is the piecewise-affine band bijection produced by `Endpoint::induced` (partitioned by byte $a \in [0, 256)$ into $B \approx 5\text{K–}12\text{K}$ bands). Because writing $\text{edges}_{\text{fwd}}[\Phi(\pi_{\text{ret}}(j))]$ in $L$-order scatters across 256 active write streams in `edges[..m]`, `OpenCells` pays `OutQ16` in `Pass1` (`5.01 Ir/B`, 256 random chunk queues in `out[..n]` with 32 B `iota` writes per thin run, `Spill`, epoch cuts, and `out.resize(n + 16, 0)`) to group $L$-ranks by byte $a$ before `Wire`.

**Core structural transformation (Inverse-Order `LF` Open Wiring):** Take the exact graph inverse $T_{\text{bwd}} = T_{\text{fwd}}^{-1}$:
$$\text{edges}_{\text{bwd}}[j] = (\text{code}(\pi_{\text{ret}}(j)) \ll \text{bits}) \mid \Phi(\pi_{\text{ret}}(j)) \quad \text{for } j = 0, 1, \dots, m - 1.$$

1. **Exactness theorem:** For every input column $L[0..n)$ (valid BWT or arbitrary/non-BWT/multi-cycle/periodic) and any `p < n`, `limit >= 1`, both $\pi_{\text{ret}}$ and $\Phi$ are bijections on $[0, m)$, so $T_{\text{fwd}}(u) = \pi_{\text{ret}}^{-1}(\Phi^{-1}(u))$ is a bijection on $[0, m)$ and $T_{\text{bwd}} = T_{\text{fwd}}^{-1}$ reverses every directed cycle while preserving the exact word label on every edge:
   $$r_0 \xrightarrow{W_0} r_1 \xrightarrow{W_1} \dots \xrightarrow{W_{L-1}} r_0 \quad\Longleftrightarrow\quad r_0 \xrightarrow{W_{L-1}} r_{L-1} \xrightarrow{W_{L-2}} \dots \xrightarrow{W_0} r_0.$$
2. **Elimination of `OutQ16`, `Spill`, and `out` zero-fill:**
   - `Pass1` becomes a pure counting + thick-strip scan (no `OutQ16`, no `Spill`, no epoch cuts, no `out.resize(n + 16, 0)`).
   - After `Endpoint::induced`, `Wire_bwd` scans thin runs in $L$-order (`j = 0..m`) and writes **`edges_bwd[j..j+span]` as one strictly sequential write stream**, using a **2 KiB L1d-resident `ActiveBand[256]`** (`{ rem: u32, val: u32 }`) where `w <= slot.rem` holds on `~99.95%` of runs without touching `bands[]` or `cursors[]`.
3. **Zero-reversal right-aligned 4-lane backward bounded-slab walk (`Walk_bwd`):**
   - Storing each short word (`len <= 16`) right-aligned in `inline_right[code]` (`word` at `[16 - len .. 16]`) allows each of the 4 backward lanes (`SLAB = 4 KiB`, `<= 80 KiB/worker` bounded arena) to write right-to-left (`off -= len`, copying 16 B at `slab[off - 16 .. off]`), yielding **exact forward byte order** inside every slab with zero byte reversal.
   - Reversing the `<= 16` segment cycle chain and each segment's chunk indices during the existing `order` permutation (with `< SLAB` head remainders placed at segment start in the same single backward shift pass) produces byte-exact `out[..n]` at zero extra copy passes and `<= 1.00x` persistent scratch.
4. **Unlocked cross-stage compositions:**
   - Without `OutQ16`'s hardcoded `w <= 16` fast path, `LIMIT = 24` and `LIMIT = 32` become natively free of `push_slow` penalty (`-25%..-39%` `Induced` `Ir`).
   - Fusing `MTF/RLE2` directly into `Pass1_count` + a compact maximal thin-run stream (`thin_runs: Vec<u16>`, no `CAP=127` splits, no `records` materialization, no `maximal()` re-merging) removes an entire pass across the `MTF | Open` stage boundary.

## 2. Controls & Candidate Variants (Single Bounded Investigation)

All standalone probe code under `research/composition-probes/inverse-lf-open-wiring/` uses `#![forbid(unsafe_code)]` for all Open construction, wiring, walk, and verification logic (production `mibz2` dependency is called read-only as `C0` and for `Scanner`/`Runs`/`Rle`/`crc32` controls).

### Matched Controls
- **`C0_prod_open`**: Production `mibz2::open::OpenCells` (`OutQ16` + forward `wire_fwd_edges` + forward `lanes::walk`), timed both standalone (`C + E`) and full worker (`MTF + C + E + RLE1 + CRC`).
- **`C1_matched_fwd`**: Verbatim forward `OpenCells` (`OutQ16` + `Endpoint` + `wire_fwd_edges` + forward `lanes::walk`) compiled inside the exact same standalone probe crate so compiler/inlining/LTO boundaries match the candidates identically.

### Candidate Progression (Append-Only Within This Investigation)
- **`V1a_inv_reread`**: Exact inverse `LF` wiring (`Pass1_count` + `Endpoint` with right-aligned `inline_right` + `Wire_bwd` re-reading `records` directly with 2 KiB `ActiveBand[256]`) + `Walk_bwd` (4-lane right-aligned bounded slabs). Zero `OutQ16`, zero `Spill`, zero `out` zero-fill, `0 B` extra scratch.
- **`V1b_inv_thinbuf`**: Same as `V1a`, except `Pass1_count` writes a compact maximal-merged `thin_runs: Vec<u16>` (`((c as u16) << 8) | (w as u16)`, thick runs and `p`-splits already resolved) so `Wire_bwd` scans a branchless maximal-thin stream.
- **`V2_inv_limit24` / `V2_inv_limit32`**: Best of `V1a`/`V1b` with `LIMIT = 24` and `LIMIT = 32` (recalibrated `Cap::dense`, checking peak per-worker memory).
- **`V3_inv_fused_mtf`**: Cross-stage `MTF -> Pass1_count + thin_runs` fusion (eliminating `CAP=127` splitting, `records: Vec<u16>`, and separate `Pass1`) compared end-to-end on full worker `MTF + C + E + RLE1 + CRC` against shipped `Runs::from_syms + OpenCells + RLE1 + CRC`.
- **`V4_inv_soa_endpoint`** (conditional on `V1`/`V2` clearing Stage 1): Best inverse-LF wiring + `LIMIT` + unpacked `Endpoint` links (`edges`-overlaid or bounded scratch, measuring exact peak bytes) to quantify the combined paid Open floor toward `<= 10.3 Ir/B`.

## 3. Corpora, Hardware, Build Regimes & Measurement Contract

- **Primary corpus:** Pinned `wikidata.bz2` built from `origin/bench-data:windows/wikidata-20261019/w00..w11.bin` via `bench/wikidata.py` (exact SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `431` blocks, `233` Open-admitted blocks):
  - **Train split (Stage 1 development & variant selection):** first `117` Open blocks (`wikidata_open[0..117]`).
  - **Held-out split (Stage 2 strict confirmation):** last `116` Open blocks (`wikidata_open[117..233]`, `104,398,845` B decoded).
- **Guard corpora (exactness & regression checks):** deterministic `guard_text.bz2` (`edf5a117...`), `guard_runs.bz2` (`cc0b5fc5...`), `guard_random.bz2` (`e55195d9...`), `guard_records.bz2` (`c98881c0...`), plus all `431` Wikidata blocks (including runts and non-Open blocks).
- **Hardware & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2/BMI2), `rustc 1.100.0`, pinned CPU 0 (`taskset -c 0`). Local VM diagnostic measurements only; not physical i9-10900K adoption evidence.
- **Build & cache regimes (both required in Stage 2):**
  - `default`: `cargo build --release` (baseline x86-64 codegen).
  - `jcc32`: `RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"` (JCC-erratum control).
  - Both `WARM` and `COLD64M` (64 MiB L3 thrash buffer touched between interleaved arms), `n = 11` interleaved rotating repeats per cell, recording nanosecond `CLOCK_THREAD_CPUTIME_ID` (`cpu_ms`, primary) and `Instant` wall (`wall_ms`, secondary). A cell is `VALID` iff control `max/min <= 1.25` (no silently dropped runs; any `VOID` run is retained in `data/`).
  - **Deterministic micro-architectural check:** Valgrind Callgrind (`--cache-sim=yes`, `32 KiB L1d / 256 KiB L2 / 2 MiB LL`) on held-out `wikidata[117..233]` reporting exact per-phase `Ir`, `L2 DLmr`, and `2 MiB LL DLmr`.

## 4. Frozen C2 Decision Rules

- **Rule 0 (Exactness, Malformed-Input Parity & Safety — mandatory):**
  1. `#![forbid(unsafe_code)]` on the standalone Open/wiring/walk modules, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings` clean.
  2. `100%` byte-exact match against `Segmented` / forward `OpenCells` on:
     - All `1,022` binary columns ($n = 1..8$) × every `p` × `limit ∈ {1, 2, 3, 4, 8}`,
     - All `1,092` ternary columns ($n = 1..5$) × every `p` × `limit ∈ {1, 2, 4}`,
     - `300` seeded random multi-cycle/periodic/degenerate columns (`n = 1..2048`),
     - `431/431` Wikidata blocks (all `233` Open + `198` runts/non-Open) and `100%` of guard blocks,
     - Corrupt/malformed input parity (`NotBz2`, truncated stream, CRC mismatch, invalid `orig_ptr`, non-BWT multi-cycle columns hitting step/byte bounds).
- **Rule 1 (Paid Open `C + E` Gate — held-out `wikidata[117..233]`):**
  - **PASS** iff the frozen best candidate from Stage 1 achieves:
    1. Thread-CPU median ratio **`<= 0.92x`** (`>= 8%` speedup) vs **both** `C1_matched_fwd` and `C0_prod_open` with 95% paired bootstrap CI upper **`< 0.95`** across all `VALID` cells of `{default, jcc32} × {WARM, COLD64M}`;
    2. Deterministic Callgrind `Pass1 + Wire` `Ir` reduced by **`>= 40%`** and total Open `C + E` `Ir` reduced by **`>= 15%`** vs `C1_matched_fwd`;
    3. Peak kernel memory `<= 1.02x` of `C1_matched_fwd` (`<= 1.00x` for `V1a`, and `<= +50 KiB/worker` for `LIMIT = 24..32`), and `2 MiB LL DLmr <= 1.05x` of `C1_matched_fwd`.
  - Otherwise **FAIL / SCOPED OBSTRUCTION** (retain exact measurements and mechanism diagnosis; never relax gates retroactively).
- **Rule 2 (Full Worker `MTF + C + E + RLE1 + CRC` Paid Gate — held-out `wikidata[117..233]` & guards):**
  - **PASS** iff combined best candidate achieves **`<= 0.92x`** (95% CI upper `< 0.95`) vs shipped `Runs::from_syms + OpenCells + RLE1 + CRC` across `{default, jcc32} × {WARM, COLD64M}`, with no guard corpus regression `> 1.02x` on any `VALID` cell.
- **Finite budget:** 1.5 active hours; stop cleanly, commit and push all raw data, `findings.tsv`, `RESULTS.md`, and delta, integrate via PR under merge gates, and release hold well before the 19:08Z lease expiry and 18:53Z custody deadline.
