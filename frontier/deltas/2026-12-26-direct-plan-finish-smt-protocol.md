claim: decoder-composition--direct-plan-finish-smt-protocol
by: antigravity
outcome: partial
verdict: advance-minimal-5arm-i9-qualification-proposal
evidence: research/composition-probes/direct-plan-finish-smt-protocol/{README.md,QUALIFICATION_PLAN.md,findings.tsv,candidate_smt_v2.rs,replay_smt.py,results/vm-verify.txt,results/vm-residency.txt,results/replay-summary.json,results/apples-to-apples.txt}
utility: 2

# 14–20T SMT Finish-split protocol audit, bounded residency, two-sided replay, and repaired candidate

Starting from `research/direct-plan-finish-split @ 0d055ac5` and `stage-counters-i9/readback/report-smt.md` (distinct 14–20 logical-thread frontier, separate from the primary 10-worker 83.88 ms objective and non-overlapping with `#4104`/`#4109`/`#4105`/`#4106`/`#4110`/`#4111`), audited and repaired the scheduling/dataflow protocol and built a two-sided per-core-paired SMT event-driven replay (`E_smt = 1/α_plan + 1/β_finish`).

- **Caught `4.0 ms` CFS quantum artifact in `wd-x4-blocks.csv`:** 7 Open blocks (`272, 277, 278, 377, 379, 388, 389`) had all 4 copies hit by a `4.0 ms` scheduler quantum; true Open `plan` CV is **`0.251`** (not `0.564`), total `1,403.7 ms` (not `1,515.7 ms`).
- **Caught `900 KiB` `Buffer::pre` pool leak:** `mem::swap(&mut buf.pre, &mut s.ll)` contaminated **789/792** tiny blocks (`mean 44.9 B`) and **927/932** Open blocks to `pre_cap = 900,000 B` (`940.5 KiB/Buffer` vs `342.7 KiB` used). Fixed zero-lock in `candidate_smt_v2.rs` (`plan_bounded()`): VM `pkPCap` drops **`8.58–11.16 MiB → 2.58–3.43 MiB` (-69..-77%)**, `freePC` **`-50..-63%`**.
- **Caught `index_peel` unbounded `st.ready` bug under `peel_all`:** fixed by bounding `in_flight_plan + live_bufs < W`, cutting peak live buffers on `A_finish_heavy` `F=2` from **`177.5 → 8.69 MiB` (-95.1%)** and `F=4` from **`110.4 → 8.29 MiB` (-92.5%)**.
- **Repaired all 5 `candidate_smt.rs` defects** in `#![forbid(unsafe_code)]` `candidate_smt_v2.rs` (multi-epoch `rebind` growth + epoch-start `peel_locked()`, zero-deadlock `spawn_scoped`, single-lock fused `finish_and_take`/`publish_and_take`, `GlobalFifo` refill after `pick_ready()`, elastic tail help). VM verified: `240/240` exactness, `50/50` multi-epoch (`epochs >= 2`), `20/20` limit checks, malformed/stored-CRC/combined-CRC/padding-bit/false-magic/trailing-garbage, `20×` `10P+6F` cancel stress, 0 warnings, 0 unsafe.
- **Apples-to-apples falsification bars (`sibling_affine_elastic`, `W=24`, vs `base_10_tfix`):** `F=8` (`18T`) captures `96–99%` of `F=10`'s gain while leaving 2 physical cores solo. Break-even `E_smt*` = **`1.049` (A)**, **`1.050` (B)**, **`1.047` (C)**, **`1.093` (G)**; `PROMOTE` (`-5%`) requires **`1.126` (A)**, **`1.139` (B)**, **`1.211` (C)**. Comet Lake pipeline-slot ceiling before L2/LFB/turbo losses is `~1.55`.
- **No `src/` edits, no PR, no merge, no queue change, no i9 dispatch.** VM has no SMT so `E_smt` remains unmeasured; next step is independent review and optional 5-arm i9 run (`QUALIFICATION_PLAN.md`).

incidents: none
