claim: decoder-composition--smt-hol-priority-and-dedicated-finish
by: antigravity
outcome: partial
evidence: branch `research/smt-hol-priority-and-dedicated-finish` (`research/composition-probes/smt-hol-priority-and-dedicated-finish/results/replay-summary.txt`, `results/verify-output.txt`, `findings.tsv`, `MINIMAL_I9_MATRIX.md`); anchored on `origin/evidence` `042915f9538763ca5525e49e6038dc46aa42d78d` (`ten-worker-memory-traffic/run-20261226T191212Z.tar.gz`) and `0d055ac5798d815749a3bc34a2e9dde37f2a84e8:research/composition-probes/direct-plan-finish-split/results/wd-x4-blocks.csv`

# SMT 14–20T: v0.5.38-anchored replay, `10P+8F/10F` shift, terminal Condvar bug fix, and minimal i9 matrix

Anchored the distinct 14–20T Finish-only SMT frontier in fresh `v0.5.38` i9-10900K evidence (`origin/evidence 042915f95`: `127.09 ms`, `961.2u + 255.6s = 1,216.8 core-ms`, `219,041` minor faults, `3.254 GB` DRAM — revealing `~239 ms` / `47–57%` of `Finish` is kernel page faults + zeroing) plus clean min-of-4-copies `wd-x4-blocks.csv` (`8/233` genuinely slow Open blocks `>3 ms`, `CV=0.564`).

- **Ranked replay verdicts** (`research/composition-probes/smt-hol-priority-and-dedicated-finish/replay.py`, `results/replay-summary.txt`):
  - **Rank 1 (`ADVANCE` to minimal i9 screen):** `10P+8F_smt` (18T) and `10P+10F_smt` (20T) at `W=40..60` (`α=1.25`: `96.4–103.5 ms` in A/B, `117.3–117.6 ms` in C; `+229–283` extra core-ms from `71–85%` overlap). Shifts primary arm up from `PLAN_I9.md`'s `10P+6F` (`+15.8 ms` better in A, widens break-even `α_smt` from `1.48–1.61×` to `1.65–1.83×` / `η_smt >= +0.09..+0.21`).
  - **Load-bearing knee:** `W=16` loses `+15–25 ms` vs `W=40` due to the 8 heavy Open blocks; `W=32..60` saturates; `W=80` starts L3 regression. `buf.pre` cap hits `900 KB` on `99.5%` of blocks (`50.9 MiB` worst-case RSS risk at `W=40, F=10`).
  - **Top physical risk:** Kernel fault contention `gamma_k` (`0→0.08`: `+12.7 ms`) is `~10×` more impactful than cross-core `Program+tape` transfer (`0→30 ns/KiB`: `+1.3 ms`).
  - **Neutral:** `solo_first` HoL-gap (`±0.8 ms` at `W=40`). Keep `hol_gap=0` default.
  - **STOP:** `10P+4F_smt` (Finish-starved in A/B), `8P/9P_solo + F_FF` dedicated Finish cores (dominated across A/B/C even with `-50 ms` cliff relief, regresses `text`/`random` guard `1.102×`), and `solo_first_lpt` (`+7.0` to `+16.7 ms` HoL penalty).
- **Safe `#![forbid(unsafe_code)]` survivor (`solo_first_hol.rs`) & upstream bug caught:** Fixed terminal `Condvar` lost-wakeup hang when `st.front == st.pending.len()` (caught live on `trailing_garbage: strict`; **also present in `direct-plan-finish-split/candidate_smt.rs`!**), spawn-error deadlock, work-discarding single-epoch restart, and serial wake cascade. Verified offline on `bfa29cfd1`: 48/48 direct + 3/3 `>24×` cap refusal + 8/8 multi-epoch (`3–7` epochs) + limit enforcement + 177/177 malformed/CRC fuzz (`false_ok=0`).
- **Next action:** Fold `MINIMAL_I9_MATRIX.md` (5-arm Stage 1 screen: `base_10H`, `10P+8F_pinned`, `10P+10F_pinned`, `10P+8F_unpinned`, `10P+8F_solo1_g2`, measuring `cycles:k`, `cycles:u`, IMC R/W, and per-role overlap) into the single coordinated i9 SMT run. Do not run unpatched `candidate_smt.rs`.
- **Scope:** No heavy CI, no i9 dispatch, no queue edit, no PR, no merge, no CPU-model-specific dispatch, no early-length CRC bypass.
