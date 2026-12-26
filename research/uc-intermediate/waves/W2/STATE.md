# W2 state

- Designed 2026-12-26 from waves/W1/RANKING.md (seeds S1-S5, completeness critique) and the principal's reading of the
  prior interval-walk floors. Exact script: `workflow.js` (this directory). Inputs frozen at the W1 close commit:
  model/MODEL.md (+ Corrections), model/CLOSURES.md, waves/W1/*, map/open-route.md, census/out/, model/inputs/.
- Shape: SPI group (spi-consumer, spi-cell-kernel, spi-forest-kernel, retained-set-frontier) in parallel, then one
  integrated SPI checker (held-out, malformed, independent E1 rerun); other group (literal-construction-share,
  distinct-residency, cables-multi-offset, overlay-traffic-stack) each pipelined into a conditional checker; solo
  (w1-held-verify, destination-ledger); then a rescue critic over every STOP and a ranker + completeness critic.
- Outputs: `<key>.md` + `<key>/`, `spi--check.md`, `<key>--check.md`, `RESCUE.md`, `RANKING.md`.
- E1 kernels are isolated crates under each worker's dir with their own target dirs (gitignored).
- Launched 2026-12-26 as run `wf_1078427f-e86` (task wqr7bn2l2) from the committed `workflow.js` at 43970de3.
  Resume: Workflow({scriptPath: "<repo>/research/uc-intermediate/waves/W2/workflow.js", resumeFromRunId:
  "wf_1078427f-e86"}); if the session is gone, rerun workflow.js (results are files here).
- 2026-12-26T22:16:05Z completed: 14 agents, 0 errors; RESCUE.md, RANKING.md written; recorded in MANIFEST, LOG, CLOSURES, MODEL Corrections.
