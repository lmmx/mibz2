# `bench-par-fused-lowt-i9`: `all_4t` Root-Cause Attribution & 1–4T (+ `all_6t`) Breadth Screen

*Investigation: `decoder-composition--par-fused-10t` / `par-fused-lowt-breadth` (owner amendment, 19 December 2026). Follows `bench-par-fused-breadth-i9` (`origin/evidence` `fee76d7b`, `PROMOTE_SCOPED(6c_6t, all_8t, all_10t)`).*

## 1. Root Cause of the `all_4t` Loss in `bench-par-fused-breadth-i9`

In `bench-par-fused-breadth-i9` (`par-fused-breadth-i9/run-20261219T221629Z.tar.gz`, SHA-256 `83632eaa6f6a3805409633537c7a64c02302c5bc817b59b3335c1e5579298080`), `par_fused` passed every §1 hard gate and passed §2 on `1c_1t`, `2c_2t`, `4c_4t`, `6c_6t`, `all_8t`, and `all_10t` in both `default` and `jcc32`. The single failing placement was `all_4t` (4 requested threads unpinned on 10 physical cores / 20 CPUs):

| Build | Corpus | Placement | `stream_default` wall / CPU (`cpu/wall`) | `inmem_default` wall / CPU (`cpu/wall`) | `par_fused_into` wall / CPU (`cpu/wall`) | `par_fused_inmem` wall / CPU (`cpu/wall`) |
|---|---|---|---:|---:|---:|---:|
| `default` | `wikidata_x4` | `4c_4t` | 286.27 ms / 1000 ms (**3.49×**) | 287.95 ms / 1000 ms (**3.47×**) | 249.61 ms / 990 ms (**3.97×**) | 251.55 ms / 990 ms (**3.94×**) |
| `default` | `wikidata_x4` | `all_4t` | 220.39 ms / 1020 ms (**4.63×**) | 219.22 ms / 1010 ms (**4.61×**) | 250.20 ms / 990 ms (**3.96×**) | 251.96 ms / 995 ms (**3.95×**) |
| `jcc32` | `wikidata_x4` | `4c_4t` | 286.39 ms / 995 ms (**3.47×**) | 288.76 ms / 1000 ms (**3.46×**) | 250.15 ms / 1000 ms (**4.00×**) | 252.39 ms / 995 ms (**3.94×**) |
| `jcc32` | `wikidata_x4` | `all_4t` | 218.76 ms / 1020 ms (**4.66×**) | 218.60 ms / 1015 ms (**4.64×**) | 251.15 ms / 995 ms (**3.96×**) | 253.74 ms / 1005 ms (**3.96×**) |
| `default` | `wikidata` | `4c_4t` | 76.53 ms / 250 ms (**3.27×**) | 76.98 ms / 250 ms (**3.25×**) | 64.33 ms / 250 ms (**3.89×**) | 64.96 ms / 250 ms (**3.85×**) |
| `default` | `wikidata` | `all_4t` | 60.12 ms / 260 ms (**4.32×**) | 60.20 ms / 260 ms (**4.32×**) | 65.10 ms / 250 ms (**3.84×**) | 65.72 ms / 250 ms (**3.80×**) |
| `jcc32` | `wikidata` | `4c_4t` | 76.61 ms / 250 ms (**3.26×**) | 77.11 ms / 250 ms (**3.24×**) | 64.89 ms / 260 ms (**4.01×**) | 66.26 ms / 255 ms (**3.85×**) |
| `jcc32` | `wikidata` | `all_4t` | 60.24 ms / 260 ms (**4.32×**) | 59.94 ms / 260 ms (**4.34×**) | 65.10 ms / 250 ms (**3.84×**) | 65.91 ms / 260 ms (**3.94×**) |

**Confirmed mechanism from code and CPU counters (not like-for-like):**
- At `threads = 4` unpinned (`all_4t`), `StreamDecoder::new(4, 16, k)` does not trigger `trim_cell` (`TRIMMED_AT_FOUR = 3` only triggers when pinned 1 CPU per core on 4 cores). It therefore spawns **4 `OpenCells` workers + 1 dedicated `mibz2-scan` thread** (`src/parallel.rs`), alongside the caller and feeder (`mibz2-read` in `BzReader::parallel`, `src/read.rs`) = **6–7 OS threads**. On 10 unpinned physical cores, those helper threads occupy idle cores beyond the requested 4, achieving **4.61–4.66× CPU/wall** on Wikidata ×4 (4.32–4.34× on ×1) while burning *more* total CPU (1010–1020 ms vs 990–1005 ms).
- `par_fused` at `threads = 4` spawns `threads - 1 = 3` background threads + calling thread = **4 OS threads total** (`src/pooled/par_fused.rs`), strictly honouring the 4-thread budget (**3.95–3.97× CPU/wall**, invariant between pinned 250 ms and unpinned 250 ms).
- The entire `all_4t` wall gap (`250 / 220 = 1.136×`) is explained by the core-count mismatch (`4.63 / 3.96 = 1.169×`), while `par_fused` uses 2–3% *less* total CPU.

## 2. Question Settled by This Frozen Re-Run

1. Across **1–4 threads**, both pinned (`1c_1t`, `2c_2t`, `3c_3t`, `4c_4t`) and unpinned (`all_1t`, `all_2t`, `all_3t`, `all_4t`), plus the unpinned 6-thread boundary (`all_6t`), which regimes pass `docs/team/PERFORMANCE-POLICY.md` §1 & §2 with:
   - **Strict core budget (`par_fused_into`, `par_fused_inmem`):** `threads` total OS threads (`threads - 1` background + calling thread), never exceeding `threads` cores.
   - **Spare-core parity (`par_fused_spare_into`, `par_fused_spare_inmem`):** when unpinned with spare physical cores (`2 <= threads < phys_cores`), `threads` background workers + calling thread = `(threads + 1).min(phys_cores)` total OS threads (matching `StreamDecoder`'s `threads` workers + `1` scanner thread). At `threads == 1` or pinned `threads == phys_cores`, identical to strict.
2. Does matching `StreamDecoder`'s extra scanner core (`par_fused_spare`) eliminate the `all_4t` (and `all_6t`) wall loss while keeping total CPU <= `stream_default`, and do `1T` (`0.69×` pinned) and `2T` (`0.62×` pinned) pass both pinned and unpinned under strict `threads` cores?

## 3. Placements, Corpora, Arms & Telemetry

- **Placements (9):** `1c_1t`, `all_1t`, `2c_2t`, `all_2t`, `3c_3t`, `all_3t`, `4c_4t`, `all_4t`, `all_6t` (dynamic physical-core discovery from `lscpu -e`, zero CPU-model checks).
- **Corpora:** `text`, `runs`, `pattern`, `wikidata` (×1) on all 9 placements; `wikidata_x4` on `4c_4t`, `all_4t`, `all_6t` (39 cells total).
- **Arms per cell (Williams-balanced rotated interleaved order, `ROUNDS=12` + 1 warmup, `default` and `jcc32` builds):**
  - Pinned placements & `all_1t`: `stream_default`, `inmem_default`, `par_fused_into`, `par_fused_inmem`.
  - Unpinned `all_2t`, `all_3t`, `all_4t`, `all_6t`: adds `par_fused_spare_into` and `par_fused_spare_inmem` (`(threads + 1).min(phys_cores)` total cores).
- **Per-sample telemetry:** `wall_s`, microsecond `user_s`/`sys_s`/`cpu_s`, `cpu_wall = cpu_s / wall_s`, `peak_os_threads` (sampled from `/proc/self/status` `Threads:`), `rss_kb` (`VmHWM`), `minflt`, exact `out_bytes` and pre-timing SHA-256.

## 4. Frozen Decision Rule (`score_lowt.py`)

Under `docs/team/PERFORMANCE-POLICY.md` §1, §2 rules 1–4, and §2d (frozen before data):
1. **§1 Hard gates:** byte-identical SHA-256 on every `(build, corpus, placement, arm)` and 0 mismatches on the deterministic malformed-input error parity suite across `text`, `runs`, `pattern`, `wikidata` at threads `1, 2, 3, 4, 6` (both strict and spare worker counts). Any failure -> `HOLD`.
2. **§2 Per-placement scoring** in both `default` and `jcc32` builds for both `into` vs `stream_default` and `inmem` vs `inmem_default`:
   - Evaluates **strict** (`par_fused_*`) on all 9 placements and **spare** (`par_fused_spare_*`) on `all_2t`, `all_3t`, `all_4t`, `all_6t` (with strict on `1c_1t`, `all_1t`, `2c_2t`, `3c_3t`, `4c_4t`).
   - Emits exact passing placement sets for strict and spare modes:
     - `PROMOTE_LOWT_STRICT_ALL`: strict passes all 9 placements.
     - `PROMOTE_LOWT_SPARE_ALL`: spare-core parity passes all unpinned `2–6T` placements and strict passes `1T` + all pinned `1–4T` placements.
     - `PROMOTE_LOWT_SCOPED(strict=[...], spare=[...])`: exact non-empty subset of passing regimes for scoped promotion (e.g., `1T`, `2T`, pinned `3c_3t`/`4c_4t`, etc.).
     - `HOLD`: §1 fails or no placement passes §2 in both builds.

## 5. Budget

- **Command:** `just bench-par-fused-lowt-i9` / `just submit bench-par-fused-lowt-i9` (`expect=25m`).
- **Validator:** `just validate-bench-par-fused-lowt-i9`.
