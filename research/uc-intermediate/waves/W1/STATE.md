# W1 state

- Launched 2026-12-26 as a resumable build-free workflow, run `wf_34934b57-df2`; exact script `workflow.js` (this
  directory). Inputs frozen at commit e4b03351 + the MODEL.md naming correction: model/MODEL.md, map/open-route.md,
  census/out/base-*.tsv, model/inputs/.
- Shape: 8 inventors (interval-maps, return-word-quotients, text-order-reconstruction,
  compressed-permutations-residency, alternate-factorizations, front-fused-construction, literal-regime,
  short-context-blocks), each pipelined into an adversarial checker when any body is candidate/near-bar or has
  net_hi >= 9.80; one ranker + completeness critic after all.
- Outputs: `<angle>.md` + `<angle>/`, `<angle>--check.md` + `<angle>--check/`, `RANKING.md`.
- Resume after an interruption: Workflow({scriptPath: <session>/workflows/scripts/uc-w1-...-wf_34934b57-df2.js,
  resumeFromRunId: "wf_34934b57-df2"}); if the session is gone, rerun `workflow.js` (results are files here).
- Completed 2026-12-26: 11/11 agents, 0 errors. Results: RANKING.md (verdicts, closures, W2 seeds S1-S5, completeness
  critique). Recorded in MANIFEST.md, LOG.md, model/CLOSURES.md and MODEL.md Corrections.
