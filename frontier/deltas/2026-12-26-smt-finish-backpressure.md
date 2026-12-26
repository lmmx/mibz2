# 2026-12-26 — `decoder-composition--smt-finish-backpressure`

- **Scope:** Distinct 14–20 logical-thread Finish-only SMT helper frontier on `i9-10900K` (10 full `Open` `Decoder` workers + 4–10 zero-`Decoder` Finish helpers). Draws read-only on `research/direct-plan-finish-split` @ `0d055ac5798d815749a3bc34a2e9dde37f2a84e8`. Does **not** touch the primary 10-worker 83.88 ms objective, actively held `decoder-composition--idle-smt-finish` (`research/composition-probes/idle-smt-finish/`), `#3296`'s 19-`OpenCells` path, or production dispatch.
- **Branch / Artifacts:** `research/smt-finish-backpressure` (`research/composition-probes/smt-finish-backpressure/`): `PROTOCOL.md`, `replay_smt.py`, `results/replay-results.json`, `candidate_bp.rs` (`#![forbid(unsafe_code)]`, 0 warnings), `repro_terminal_deadlock.rs`, `bp_driver.rs`, `stage_bp.py`, `QUALIFICATION_I9.md`, `findings.tsv`, `README.md`.
- **Six defects found in `candidate_smt.rs` (`0d055ac5`):**
  1. Terminal `finish_cv` wakeup deadlock (reproduced deterministically: `repro_terminal_deadlock.rs bug` hangs past 2 s timeout; `fixed` exits 0).
  2. Silent `spawn_scoped(...).ok()` deadlock (no `cancel()`).
  3. Unrecycled elastic Finish wakeup (`plan_cv` notified before `st.free.push`, never after).
  4. Multi-epoch output growth restart (`st.need != 0` calls `budget::attempt_budget`).
  5. Block-count `window = 40` ignores `pre_cap = 878.9 KiB` per reused `Buffer` (3.16× mean Open tape `277.8 KiB`, held even by the 792/1,724 tiny blocks).
  6. 2-lock unguarded wakeups + FIFO cross-core `Buffer` ping-pong (`556.0 MiB` xfer+rfo).
- **Event-driven SMT replay & priced model (`replay_smt.py`, `wd-x4-blocks.csv`):**
  - Corrected `PLAN_I9.md`'s flat `α_smt = 1.25×` (Plan-only slowdown = `E_smt = 1.80`, not `1.25`).
  - `10P+10F`, `SiblingLocal`, `byte_cap=6 MiB`, `detach_tiny=4 KiB`, mid band break-even / 2% / 5% aggregate `E_smt*`: `A_58_42` `1.099 / 1.130 / 1.175`, `V0533_64_36` `1.119 / 1.165 / 1.227`, `B_66_34` `1.134 / 1.176 / 1.243`, `C_81_19` `1.308 / 1.419 / 1.614` (`FALSIFIED_LIKELY` if Plan stays 81%).
  - `detach_tiny` + `SiblingLocal` + `piggyback` + `waiter_guard` + `batch_peel` cuts `xfer+rfo` `556.0 → 129.2 MiB` (-76.8%), `allocs` `49 → 28` (-42.9%), `pre_cap` `42.1 → 24.0 MiB` (-43.0%), `ovh` `4.77 → 2.01–2.48 ms`.
  - Unpinned CFS mis-pairing cliff (`B_66_34`, `10P+6F`, `β_P=1.15, β_F=1.60`): `p_mis=0.0` `110.0 ms` (`0.875×`) vs `p_mis=0.3` `127.6 ms` (`1.014×`) — explicit sibling affinity is mandatory.
- **Rust prototype verification (`candidate_bp.rs`, 4-vCPU non-SMT VM; no i9 wall claim):** 252/252 corpus×F×topology×policy byte-exact; multi-epoch growth preserves completed work (`2` epochs / `1` plan on `repetitive_4m_9`, `3` epochs / `6` plans on `text_5m_9`); `1 KiB` byte-budget progress PASS; 8/8 malformed/CRC/false-magic exact error match (zero CRC bypass); spawn failures `0..8` & Plan/Finish panics (incl. elastic Finish) clean unwind; 200/200 randomized stress PASS. VM protocol telemetry (`big_mixed`, `4 MiB` `detach_tiny=4K`): `locks 517→403 (-22.1%)`, `wakes 603→174 (-71.1%)`, `alloc 42→16 (-61.9%)`, `sameC 24.4%→73.2%`, `pkPreM 47.69→19.10 MiB (-60.0%)`; at `2 MiB`, `alloc=8`, `pkPreM=10.41 MiB (-78.2%)`.
- **Ranked handoff / next action:** Ready for **minimal 5-arm i9 screen** (`QUALIFICATION_I9.md`, ~10–12 min, NOT queued/dispatched) once `decoder-composition--idle-smt-finish` and active 10-worker queue items clear. No PR, merge, queue edit, or i9 dispatch performed.
