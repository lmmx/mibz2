# Round 3: Runnable candidates, verification, frozen i9-10900K forecasts, and qualification plan

Branch: `research/decode-parallel-multicore-scaling` (from `origin/master` `29ce1ebc`, `v0.5.38`).
No production merges, no i9 dispatch, no heavy CI, no release changes.
All four patches are **100% safe Rust** (`#![forbid(unsafe_code)]` preserved in `src/open/out_tail_tour/program.rs` and `src/placed.rs`) and pass `git apply --check` cleanly against `29ce1ebc`.

## 1. Honest framing vs the 83.88 ms target

`v0.5.38` fresh contiguous `decode_parallel` on Wikidata ×4 (838,800,784 B, 10T, i9-10900K) is **125.77 ms** (target **83.88 ms**, gap **−41.89 ms**).
- **Scheduling, locality, and L1d tile tuning alone cannot close 41.89 ms.** Serial/idle/critical-path slack on the real i9 is `3.4% ≈ 4.6 ms` (`output-reuse` `arm=0` `tot/call = 9.66×`, `arm=BSW` `9.92×`; PR #4100 `0.5.38` bound `6.72 ms`).
- **The largest multicore-scaling losses** are:
  1. **Fresh-output kernel zeroing + co-running `κ` inflation** (~22–23 ms, `contended-first-touch`: `κ` rises `3,685 → 4,214` cyc/page at 10W) — fixed only by non-fresh output (outside fresh `Vec<u8>` contract) or faster OS/THP provisioning (`owned-huge-first-touch` STOP on fragmentation).
  2. **Shared 20 MiB L3 eviction of worker `Plan` buffers** by 838.8 MB streaming `dst` + 43 live `Buffer`s (`peak_pending_cap_bytes = 41.06 MB = 2.05× L3`): **`+390.4 M` cyc (`+79.8 core-ms ≈ +8.0 ms`)** across `mtf_rle2`, `pass1`, `induction`, `wiring` (`+33.1%` CPI!), and `chase_or_walk` (`+9.3%` CPI!) in `par-fused-i9` (same-run 10W vs 10W). Partially attacked orthogonally by `A2` (PR #4104/#4109), `O1–O3` (PR #3936), and our **C1 / C2**.
  3. **DDR4 bandwidth saturation knee (~26 GB/s)**: `0.5.35` moved `3.457 GB` in `135.45 ms` (`25.5 GB/s`, 75% of 33.8 GB/s max). At `83.88 ms`, `3.457 GB` would need `41.21 GB/s` (**+621 MB over ceiling**).
  4. **Non-output minor faults from excess live `Buffer`s** (`~13,665` faults; `output-reuse` `arm=S` removed them and gained **−5.87 ms, −4.3%**).
  5. **L1d (`32 KiB`) eviction of `Program::emit`'s `32 KiB` CRC tile** before `crc::update_with` runs (often `36–48 KiB > 32 KiB D1` once a full page finishes).

## 2. Runnable candidate patches (orthogonal to #4104, #4105, #4106, #3923, #3936, #3987, #4100, #4101)

| Patch | Files touched | Mechanism | Local verification |
|---|---|---|---|
| **`c1.patch`** | `src/open/out_tail_tour/program.rs`, `src/open.rs`, `src/placed/contiguous.rs` | **`early_len_direct_emit`**: publish exact decoded length right after `interval_rle::edited_length` (before `chase_pages`). Advance `offset_front` through contiguous known lengths, peeling disjoint `dst` slices immediately. When `dst[i]` is already assigned, chase into `Decoder`'s private hot tape (`direct_tape`, never swapped with `s.ll`) and emit straight into `dst` reading `o.inline16`/`o.lens`/`o.spelling` in place — bypassing `Buffer`, `pending`, and cross-worker handoff. Includes `C2` (`inline_front`, `producer_sticky_buf`, targeted `wake_one`/`wake_all`). Zero-redecode epoch growth preserved (`ready_finishes` drains `< front` even when `st.need != 0`). | **27/27** `placed::contiguous` + `budget` lib tests pass; **`ALL_VERIFY_PASS`** (wikidata 1/4/10W, text-x8 4/10W, wikidata-x4 10W, 3 forced multi-epoch growth tests, alt-runt-text, runts-200, empty, dense false magic, truncated, bit-flipped, trailing garbage — exact byte & `Error` Debug parity). *Note: 3 dead_code warnings on superseded `plan`/`capture`/`try_program*` methods; clean up with `#[cfg(test)]` if promoted.* |
| **`c2.patch`** | `src/placed/contiguous.rs` | **Minimal scheduling-only subset**: `inline_front` (when `Plan(i)` finishes at `i == st.front`, immediately claim and finish without dropping mutex or waking siblings), `producer_sticky_buf` (per-worker `free: Vec<Vec<Buffer>>` with sibling steal fallback), targeted `wake_one` (with `wake_all` when `front == len` or `need != 0` or `failed`). | **27/27** `placed::contiguous` + `budget` lib tests pass (caught and fixed a real `wake_one` exit deadlock in draft!). **`ALL_VERIFY_PASS`** on identical matrix. |
| **`c3_tile8.patch`** | `src/open/out_tail_tour/program.rs` (1 line) | Lower `Program::emit` `TILE` from `32 << 10` to `8 << 10` (no staging buffer, no copy — only the `crc::update_with` flush threshold on `dst`). Distinct from `deferred-tour-writer-cost` arm C/D (which copied through an 8 KiB staging buffer). | Cachegrind (`w00.bz2`, 37 blocks, 19.8 MB out, `D1=32K/8w, LL=2M/16w`): **`D1m −4.88%`, `D1mr −6.73%` (`−206,814`)**, `LLdm −0.19%`, `Ir +0.21%`. |
| **`c3_tile16.patch`** | `src/open/out_tail_tour/program.rs` (1 line) | Lower `Program::emit` `TILE` from `32 << 10` to `16 << 10`. | Cachegrind (`w00.bz2`): **`D1m −3.63%`, `D1mr −4.98%` (`−153,060`)**, `LLdm −0.12%`, `Ir +0.08%`. |

## 3. Observed local telemetry (4-vCPU VM — structural metrics only, NOT i9 wall evidence)

### 3.1 `C1` vs `C2` structural metrics (`verify_candidate bench`, `wikidata-x4.bz2`, exact hash `a863161270fb45a5`)

| Config | `w` | `pkB` | `pkP` | `pkF` | `byp_all` / `byp_full` | `inl` | `p2f_diff` (`full`) | `f2p_diff` | `n1` / `na` | `minflt` |
|---|---:|---:|---:|---:|---|---:|---|---:|---|---:|
| `C2` | 4 | 17 | 16 | — | 0 / 0 | 317–359 | 1,017–1,158 (—) | 394–537 | 159–497 / **0–1** | 211,617–212,187 |
| **`C1`** | 4 | **14–16** | **14–15** | **8–9** | 476–647 / **404–525** (43–56%) | 45–66 | **814–970** (**265–368**, 28–39%) | **299–419** | 58–221 / 13–25 | 210,268–212,519 |
| `C2` | 10 (2.5× oversub) | 43–44 | 39 | — | 0 / 0 | 151–181 | 1,338–1,349 (—) | 685–800 | 761–808 / **1** | 220,667–222,549 |
| **`C1`** | 10 (2.5× oversub) | **38–39** | **37–39** | **20–21** | 225–332 / **215–327** (23–35%) | 56–78 | **1,223–1,292** (**493–586**) | **603–768** | 265–663 / 19–43 | 219,793–223,062 |

- On `text-x8` (`64` full non-`Program` blocks, `w=4`): **`C1`** achieved `pkB=6–7` (vs 16 window), `pkP=pkF=2–4`, `byp_full=38–44 / 64 (59–69%)`, `p2f_full_diff=16–24 / 64`, **`minflt −545 (−2.08%)` vs `base`**.
- On `wikidata-x4`, `C1`'s raw `minflt` vs `base` was `+236 (+0.11%)` at `w=4` and `+481 (+0.21%)` at `w=10` because: (a) 2.5× oversubscription on 4 vCPUs (`nivcsw=644`) drops `byp_full` from the simulated `64%` to `23–35%`, and (b) when `C1` falls back to `Pending`, swapping `direct_tape` with `buf.pre` (which holds a 900 KiB `s.ll` buffer before `A2`!) grows `direct_tape`. **Composing `C1` + `A2` (#4104/#4109) eliminates that swap bloat completely.**

### 3.2 Cachegrind `TILE` sweep (`w00.bz2`, 37 blocks, 19.8 MB out, `I1=32K/8w, D1=32K/8w, LL=2M/16w`)

| `TILE` | `Ir` | `ΔIr` | `D1` misses | `D1mr` | `ΔD1mr` | `LLdm` (`2 MiB`) | `ΔLLdm` |
|---:|---:|---:|---:|---:|---:|---:|---:|
| **`8 KiB`** | 204,027,728 | +0.21% | 4,074,381 | 2,866,356 | **−6.73%** (−206,814) | 686,055 | −0.19% |
| **`16 KiB`** | 203,756,412 | +0.08% | 4,128,242 | 2,920,110 | **−4.98%** (−153,060) | 686,490 | −0.12% |
| `32 KiB` (shipped) | 203,602,028 | base | 4,283,591 | 3,073,170 | base | 687,345 | base |
| `64 KiB` | 203,526,409 | −0.04% | 4,242,837 | 3,033,548 | −1.29% (−39,622) | 688,944 | +0.23% |

*(At `wikidata-x4` scale = `×42.4`, `TILE=8 KiB` removes **~8.77 M D1 read misses** for `+18.0 M Ir`, and `TILE=16 KiB` removes **~6.49 M D1 read misses** for `+6.5 M Ir`. Note: `w00.bz2` is 37 blocks of Wikidata; `text-x8` does not use `Program::emit`.)*

## 4. Frozen i9-10900K forecasts (before any i9 timing)

Anchor: `v0.5.38` (`29ce1ebc`) fresh contiguous `decode_parallel` on Wikidata ×4 (838,800,784 B, 10T unpinned) = **`125.77 ms`** (`[124.52, 130.94]`), `1,314.25 ms` process CPU, `904.2 MiB` RSS.

| Candidate | Predicted wall (ms) | Ratio vs `125.77 ms` | Expected mechanism counters (10 real cores) | Falsification / STOP rule |
|---|---:|---:|---|---|
| **`C1`** (standalone) | **120.5 – 124.5** | **0.958 – 0.990** | `byp_full`: 55–70%; `p2f_full_diff`: 8–18% (vs ~57%); `pkB`: 24–32 (vs ~40–44); `pkF`: 9–14 (vs ~19); `IMC` total: −0.10 to −0.35 GB; `wiring`/`chase` stall cycles: −5 to −15% | STOP if paired 95% CI upper bound ≥ 1.00 on `wikidata-x4` or any guard (`text-x8`, `distinct`, `mixed`, `runs`, `pattern`) > 1.02 |
| **`C1 + A2`** (composed with #4104/#4109) | **118.0 – 122.5** | **0.938 – 0.974** | Eliminates `direct_tape ↔ s.ll` bloat on the ~35% `Pending` fallback; `minflt` −4,000 to −8,000; `IMC` total −0.35 to −0.65 GB; **do not add standalone C1 + A2 gains linearly** | Same rule; compare directly against standalone `A2` arm to price C1's incremental gain |
| **`C2`** (standalone) | **124.2 – 125.8** | **0.988 – 1.000** | `na` ≈ 0–2 (vs ~1,900); `inl` ≈ 250–380; `f2p_diff` −40 to −60%; `pkB` unchanged (~40–44) | STOP if CI spans 1.00 and `C1` beats it (prefer `C1` or `C2` only if `C1` fails) |
| **`C3_tile16`** | **124.5 – 125.6** | **0.990 – 0.999** | `L1d` load misses in `Program::emit` / `crc`: −4 to −6%; `Ir`: +0.08% | STOP if CI spans 1.00 in both `default` and `jcc32` |
| **`C3_tile8`** | **124.0 – 125.5** | **0.986 – 0.998** | `L1d` load misses in `Program::emit` / `crc`: −5 to −8%; `Ir`: +0.21% | STOP if `crc` call overhead cancels `D1` saving (CI ≥ 1.00) |

**Non-goals & explicit overlap check:**
- Do **not** merge `C1` / `C2` / `C3` without a paired physical i9-10900K run in **both `default` and `jcc32` builds**.
- `C1`'s tape-hotness partially overlaps `A2` (PR #4104/#4109); always qualify **`{base, A2, C1, C1+A2, C3_tile8, C3_tile16}`** in a single paired run so no saving is double-counted.
- **`C1` + `C3_tile8`/`tile16` are 100% orthogonal** (`C1` reuses `emit_parts` with `TILE`).

## 5. Stress cases & explicit next steps for physical qualification

1. **Recommended i9-10900K recipe** (single paired matrix, 12 interleaved rounds, fresh process per decode, `default` + `jcc32`, 10T unpinned + 8-core `taskset` descriptive):
   - Arms: `base` (`29ce1ebc`), `C2`, `C1`, `A2` (from #4104), `C1+A2`, `C3_tile16`, `C3_tile8` (and optionally `C1+A2+C3_tile16`).
   - Corpora: `wikidata-x4` (primary, 838.8 MB), `1,200 distinct blocks` (~853 MB, held-out), `text-x8` (non-Open guard), `mixed` (alternating Open/non-Open), `alt-runt-text` (runt burst stress), `pattern`/`runs`/`random` guards.
   - Counters: `api_s` (call-only, drop excluded), `wall`, `ut_us`/`st_us`, `minflt`, `nvcsw`/`nivcsw`, `uncore_imc/data_{reads,writes}/`, `cycles`/`instructions`/`L1-dcache-load-misses`/`LONGEST_LAT_CACHE.MISS`, plus `C1`/`C2` structural counters (`pkB`, `pkF`, `byp_full`, `inl`, `p2f_full_diff`, `f2p_diff`, `na`).
   - Clean up the 3 dead-code warnings in `c1.patch` (gate superseded methods on `#[cfg(test)]`) before any production PR.
2. **Independent peer check requested:**
   - Review `c1.patch` `advance_offsets` / `take` / `plan_early` for any subtle deadlock or `st.need != 0` multi-epoch edge case (specifically: verify `st.finished_count == st.front` when `st.need != 0` and an earlier worker `j < st.front` returns `None` from `plan_early` due to parse failure → `pool.cancel()` sets `st.failed = true` and `wake_all` exits cleanly).
   - Check `C1`'s non-`spell-inline-long` branch (`#[cfg(not(feature = "spell-inline-long"))]`) if any non-default build disables `out-scratch-flat` or `spell-inline-long`.
3. **Bigger strategic gap (toward 83.88 ms):**
   - Closing the remaining **~34–38 ms** after `C1 + A2 + C3` requires **reducing total per-block compute + DRAM traffic**, not further scheduling tweaks: combine with `Arm R` / `O1–O3` (#3936), `S` (#4100), `settled-word-quanta` (#4101), `H81 + LB64` (#4105), and `b2v9` (#4106) once their i9 receipts land.
