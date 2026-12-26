# W2 addendum: reconciliation with six independent separator-parse checkpoints

Owner instruction (2026-12-26): read the preserved checkpoints of the independent separator-parse investigation
(six STOP verdicts), reconcile their checked Lean reference semantics, adversarial witnesses and exact primitive costs
with the W2 ledger, account for the full constructor (dictionary/spelling and working set included, never only the
cheapest fragment), keep the frozen 9.80 ms x1 bar, do not promote a free-constructor ceiling; if no exact net
survivor remains, close the family with a scoped lower-bound and counterexample synthesis, preserve its mathematics,
claim no universal inverse-BWT impossibility, spend no further wave on interval-dictionary variants, and name any
genuinely different remaining mechanism with its premise, cost and falsifying experiment.

## Pins (fetched by name; tips verified equal to the owner's SHAs)

| slug | ref | tip | research dir |
|---|---|---|---|
| spi-math-foundations | research/spi-math-foundations | 9f1511b2 | research/spi-foundations |
| ag-spi-math-basis | ag/spi-math-basis | c5561503 | research/permutation-product-probes/spi-math-basis |
| lean-bounds | research/spi-foundations-lean-bounds | 84a2b8b8 | research/explorations/spi-foundations |
| algebraic-reductions | research/spi-algebraic-reductions | d7822bc1 | research/spi-algebraic-reductions |
| spi-foundations | research/spi-foundations | 62726e27 | research/spi-foundations |
| spi-math-basis | research/spi-math-basis | ece9cba1 | research/spi-math-basis |

Each branch's other files (blog, frontier, workstation queue) are master commits after this campaign's branch point
29ce1ebc, not part of the research. Lean 4.37.1 (commit 6be762c4) installed in the scratchpad from the official
release tarball; a self-contained checkpoint file compiles in ~1.4 s.

## Shape

`workflow.js` (exact script): six readers (one per checkpoint: Lean recompiled and audited, witnesses re-run on the
campaign captures, primitive costs by evidence class, every number mapped to the W2 ledger) -> one reconciler
(unified semantics, counterexample union against W2 guards, full-constructor ledger, survivor decision, closure
draft, remaining mechanism) -> one adversarial checker. Outputs: `<slug>.md` + `<slug>/`, `RECONCILE.md`,
`RECONCILE--check.md`; the principal writes `waves/W2/SPI-CLOSURE.md`.

## Launch

- 2026-12-26 run wf_ca231cfb-0ad. Resume: Workflow({scriptPath: <session copy of workflow.js>, resumeFromRunId:
  "wf_ca231cfb-0ad"}).
- 2026-12-26 completed: 8 agents, 0 errors; RECONCILE.md, RECONCILE--check.md (PASS WITH CORRECTIONS); principal synthesis waves/W2/SPI-CLOSURE.md; ledgers re-run byte-identically.
