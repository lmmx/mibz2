# `direct-plan-finish-smt-protocol`

Distinct **14–20 logical-thread (`10P + F_smt`)** frontier study for fresh `decode_parallel` (`&[u8] -> Vec<u8>`), starting from `research/direct-plan-finish-split @ 0d055ac5798d815749a3bc34a2e9dde37f2a84e8` and archived i9-10900K evidence (`stage-counters-i9/readback/report-smt.md`, `v0.5.38`). Does **not** conflate with the primary 10-worker `83.88 ms` (`10 GB/s`) objective, does **not** resurrect extra `OpenCells` workers (`#3296`), does **not** duplicate active 10-worker stage-pool / `#4104` work, and makes **zero** `src/` or `bench/workstation-queue.txt` changes.

## Key Findings

1. **Data-quality catch in `wd-x4-blocks.csv` (`4.0 ms` CFS quantum artifact):**
   - Even after min-of-4-copies, 7 Open blocks (`idx = 272, 277, 278, 377, 379, 388, 389`) had all 4 copies hit by a `4.0 ms` Linux scheduler quantum on the shared VM.
   - Subtracting `4.0 ms` aligns all 7 within `-0.03..+0.49 ms` of OLS on `(in_bytes, tape_bytes)`.
   - True Open `plan` CV is **`0.251`** (max `3.11 ms`), **not** `0.564` (max `6.78 ms`), and `plan_x4` total is `1,403.7 ms`, **not** `1,515.7 ms`.

2. **Hidden `900 KiB` `Buffer::pre` pool leak (`pre_cap` contamination):**
   - `mem::swap(&mut buf.pre, &mut s.ll)` in `src/placed/contiguous.rs:226` leaks `Decoder::scratch.ll` (`900,000 B`) into the shared `Buffer` pool on tiny non-Open fallback blocks.
   - In `wd-x4-blocks.csv`, **789/792** tiny blocks (`mean pre_len = 44.9 B`) and **927/932** Open blocks (`mean tape = 284,490 B`) carried `pre_cap = 900,000 B` (`940.5 KiB/Buffer` vs `342.7 KiB` used — **2.74× bloat**).
   - Fixed in `candidate_smt_v2.rs` (`plan_bounded()` with `tiny_fix = true`, **0 extra mutex locks**): VM `bench_residency` cuts `pkPCap` from **`8.58–11.16 MiB` → `2.58–3.43 MiB` (-69% to -77%)** and `freePC` from **`13.73 MiB` → `5.15–6.87 MiB` (-50% to -63%)**.

3. **All 5 defects in `candidate_smt.rs` (`0d055ac5`) repaired in `#![forbid(unsafe_code)]` [`candidate_smt_v2.rs`](candidate_smt_v2.rs):**
   - Multi-epoch output growth (`st.need != 0`) preserves `plans`/`pending`/`producers`/`free` across epochs via `rebind(&mut dst[at..])` after draining already-peeled disjoint `ready` jobs (fixed a caught Epoch 2+ bug by calling `peel_locked()` at epoch start).
   - Zero-deadlock `spawn_scoped` failure handling (`cancel()` wakes all threads on spawn error).
   - Single-lock fused `finish_and_take` / `publish_and_take` (`2` locks/block vs `4` locks/block in v1).
   - Fixed `GlobalFifo` refill (`peel_locked()` called right after `pick_ready()`) and elastic tail help (`st.next == len`).
   - Bounded `live_buf` backpressure (`st.in_flight_plan + st.live_bufs < W`): prevents `peel_all`'s `st.ready` blowup! (In `replay_smt.py` on `A_finish_heavy`, broken `index_peel` hit **`177.5 MiB` peak / `180.6 ms`** at `F=2` and **`110.4 MiB` / `149.5 ms`** at `F=4`; fixed `live_buf` holds **`8.69 MiB` / `115.5 ms`** and **`8.29 MiB` / `108.2 ms`**!).

4. **Two-sided, per-core-paired event-driven SMT replay ([`replay_smt.py`](replay_smt.py)):**
   - Separates `α_plan` and `β_finish` on the `F` paired physical cores (`10 - F` cores stay solo at `1.00×`), tracks `E_smt = 1/α_plan + 1/β_finish`, and prices `magic_scan`, `serial_valid`, locks, cross-core HITM `Buffer` transfer, L3-displacement DRAM spill, VMA/RFO contention, and tail idle.
   - `base_homo10` reproduces `60.8%` cross-core handoff (`1,048/1,724`), matching `direct-plan-finish-split`'s measured `61.66%` (`1,063/1,724`).
   - **Window sweet spot (`F=6, E_smt=1.35, B_central`):** **`W = 24`** (`102.48 ms`, `0` stalls, `avgB = 3.72 MiB`, `peakB = 7.69 MiB`). Smaller `W=10..16` starves (`108.7–151.7 ms`); larger `W=40..64` spills L3 (`104.0–105.8 ms`).
   - **Apples-to-apples vs `base_10_tfix` (`tiny_inline + 1lk`, zero sync confound):**
     - `F=8` (`18` logical threads) captures `96–99%` of `F=10`'s gain while leaving 2 full physical cores solo.
     - Break-even `E_smt*` (`sibling_affine_elastic`, `W=24`, `F=8`): **`1.049` (A)**, **`1.050` (B)**, **`1.047` (C)**, **`1.093` (G)**.
     - `PROMOTE` (`>= 5%` faster than `base_10_tfix`) at `F=8` requires **`E_smt >= 1.126` (A)**, **`>= 1.139` (B)**, **`>= 1.211` (C)**.
     - **Comet Lake top-down caveat (`stage-counters-i9`):** `Plan` `BE% = 31.7%`, `Finish` `BE% = 39.7%` -> combined non-BE demand `128.6%` (`E_smt_slot <= 1.55` before L2 thrashing, LFB/SB saturation, branch aliasing, and turbo drop). A `2%` turbo drop shifts `E_smt*` up by `+0.02`.

## Verification (VM: 4 non-SMT vCPUs, zero warnings, `#![forbid(unsafe_code)]`)

- **Exactness:** `240/240` checks passed across 8 synthetic corpora (`text-1/5/9`, `records-9`, `random-9`, `pattern-1`, `runs-9`, `interleaved-tiny-big`) × 5 protocols × `tiny_fix ∈ {false, true}` × `(4,2,12)/(4,4,16)/(10,6,24)`.
- **Multi-epoch & hard limits:** `50/50` growth checks (`reserve ∈ {0, 1, 4096, len/2, len-1}`, `epochs >= 2`) + `20/20` limit-boundary checks passed.
- **Malformed, CRC & cancellation:** empty, `BZh9`, truncations, bit flips, stored block-CRC flip, combined stream-CRC flip (`len-2`), padding-bit parity (`len-1`), trailing garbage, dense false-magic, and `20×` `10P+6F` cancel stress — zero bypass, zero deadlock.
- Full outputs: [`results/vm-verify.txt`](results/vm-verify.txt), [`results/vm-residency.txt`](results/vm-residency.txt), [`results/replay-summary.json`](results/replay-summary.json), [`results/apples-to-apples.txt`](results/apples-to-apples.txt).

## Reproduce

```sh
python3 research/composition-probes/direct-plan-finish-smt-protocol/replay_smt.py
python3 research/composition-probes/direct-plan-finish-smt-protocol/stage_v2.py /tmp/smt-v2-probe
cargo build --manifest-path /tmp/smt-v2-probe/Cargo.toml --locked --release --example smt_v2_driver
/tmp/smt-v2-probe/target/release/examples/smt_v2_driver verify
/tmp/smt-v2-probe/target/release/examples/smt_v2_driver bench_residency
```

Next step: independent review and (only if scheduled by owner) the minimal 5-arm i9-10900K screen in [`QUALIFICATION_PLAN.md`](QUALIFICATION_PLAN.md).
