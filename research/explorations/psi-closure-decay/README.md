# psi-closure-decay

Exact structure of the retained first-return map Ψ_m on the 233 Open Wikidata blocks, and the pull-form literal-pair contraction (exactness + gather-traffic counts). Checkpoint: `docs/journal/2026-12-22-psi-closure-decay.md`.

- `harness/src/main.rs`: `census` (default) reports descents, translation pieces and merge bits for Ψ_m, Ψ_m², Ψ_m⁴, LF_m, LF_m², the literal-pair monotonicity assertion, and k-order gather line traffic; `contract` learns one static byte partition on blocks 0–116, applies it to all blocks, checks the contracted tour byte-for-byte against the original from three start rows and counts gather lines.
- `output-wikidata-233-open.txt`: census output. `output-contract-wikidata-233-open.txt`: contract-mode output.
- Run from the repository root with `corpora/wikidata.bz2` (sha 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915); `build_open_state` is copied from `research/explorations/mathematical-sourcing-2026-12-20/harness`.
- `lean/LiteralMonotone.lean`: Lean proof of the literal-pair monotonicity theorem (compiles against `research/lean-bwt`, standard axioms only).
- `PREDICTION.md`: the prediction and decision rule, registered before any timing. `partition-frozen.tsv`: the A/B byte partition, learned on blocks 0-116 only; never refit.
- `wirepatch/`: replica of production wiring plus the fused pull-form patch, exactness checks, paired timing, an i9-sized cache replay of the gathers and a spelling replica. Run from the repository root: `wirepatch CORPUS.bz2 (wikidata|distinct) [ROUNDS] [STRIDE]`. Outputs: `wirepatch-wikidata-x1.txt`, `wirepatch-distinct.txt`. Distinct corpus: `bench/wikidata-distinct.json` (sha 3cfa7f4a...).
- No production code. Timing is a replica on one pinned VM core, anchored to production wiring's 0.453 ns/row; no i9 measurement exists. Result and verdict: journal section 6 (STOP).

- `REVIEW.md`: handoff for independent review of the Lean proof and the exactness results. `wiring-ceiling-wikidata.txt`, `wiring-ceiling-distinct.txt`: band census, skip census and the wiring dispatch ceiling (`CEILING=1`, `SKIP=1`). Journal section 7.
