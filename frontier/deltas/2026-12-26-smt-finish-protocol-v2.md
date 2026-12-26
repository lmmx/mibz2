claim: decoder-composition--smt-finish-backpressure-protocol
by: antigravity
outcome: partial
verdict: advance-smt-v2-with-byte-cap-and-thr2-for-future-i9-screen
evidence: research/composition-probes/smt-finish-backpressure/{README.md,QUALIFICATION_PROPOSAL.md,candidate_smt_v2.rs,findings.tsv,data_audit.py,sim_smt_protocol.py,results/block-audit.json,results/sim-smt-results.json,results/vm-v2-telemetry.txt}
utility: 2

# SMT Finish-split protocol audit: reproduced `candidate_smt.rs` deadlock, byte-cap backpressure, asymmetric `(α_P, α_F)` replay, and `candidate_smt_v2.rs`

On the distinct **14–20 logical-thread frontier** (`10P + F_smt` zero-`Decoder` Finish helpers; not conflated with 10-worker `83.88 ms`, zero full extra `OpenCells` workers, zero `src/` edits, zero queue/i9 dispatch):

1. **Reproduced fatal deadlock in `0d055ac5`'s `candidate_smt.rs` (`v1_repro_exit=124`):** omitted `notify_all()` when popping the final block (`st.front == st.pending.len()`), leaving the calling `Finish` thread hung forever in `__futex_wait`. Fixed with 5 other defects (spawn-failure cancel, full multi-epoch growth, `window_bytes` + `max_free` backpressure, waiter-counted dual `Condvar`s, portable `OwnerLocalSteal`) in `#![forbid(unsafe_code)]` [`candidate_smt_v2.rs`](../../research/composition-probes/smt-finish-backpressure/candidate_smt_v2.rs) (0 warnings; 6/6 corpora, 51/51 malformed/error parity, 80/80 multi-epoch growth, reservation refusal + late-corruption exact `StreamCrc` parity, 500/500 exit-wakeup stress).
2. **Corrected `wd-x4-blocks.csv` CFS artifact:** min-of-5 (adding `wd-x1`) proves 7 Open blocks retained a `+4 ms` VM CFS quantum in `min4`; true Open `plan_us` CV is `0.251` (`348.42 ms`), not `0.564` (`378.93 ms`). `r(plan, in_bytes) = 0.939`, `r(plan, fwarm) = 0.894`, `lag-1 autocorr = 0.669`.
3. **Key replay results (`sim_smt_protocol.py`):**
   - Naive `W=16` slot cap starves on Wikidata's `[tiny, Open]` alternation (`+18.5 ms` HoL loss); byte-bounded `W=40, B=4 MiB` achieves `0.0 core-ms` HoL at `3.4–4.3 MiB` peak pending.
   - `sibling_local 10P+10F` with `steal_threshold=2` slashes cross-core `Buffer` transfer from `70.7%` (`9.11 core-ms`) → `7.8%` (`0.01 core-ms`, only tiny blocks stolen), beating `global_elastic 10P+6F` by `-2.91 ms` (up to `-5.63 ms` on heavy-tail).
   - **Falsifier (symmetric `α_P=α_F=α`, priced `W=40, B=4 MiB`):** promote (`<= 119.48 ms`) needs `η_smt >= +0.11..+0.15` (`α <= 1.72–1.80`); STOP (`>= 125.77 ms`) at `η_smt <= +0.02` (`α >= 1.96`). Fungible compute overstates actual wall speedup by `11–14%`; SMT Finish-split alone cannot reach `83.88 ms`.
4. **VM telemetry lesson (non-SMT 4-vCPU):** `OwnerLocalSteal` lifts owner-local handoff `22.9% → 62.5% (thr=2, B=4M) → 78.1% (B=2M)`, `sys_ms = 10–40 ms`. Raise `shrink_pre_over` to `>= 1 MiB` (`640 KiB` churned all 64 `records` blocks).

**Next step:** Wait for `#4104`/`#4105`/`#4106`; if later queued, run the 5-cell unpinned + diagnostic-pinned screen in `QUALIFICATION_PROPOSAL.md` (`~18–22 min`, no CPU-model-specific production dispatch). Note: update `shrink_pre_over` default from `640 KiB` to `1 << 20` before staging an i9 run.

incidents: none
