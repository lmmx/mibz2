# psi-closure-decay

Exact structure of the retained first-return map Ψ_m on the 233 Open Wikidata blocks, and the pull-form literal-pair contraction (exactness + gather-traffic counts). Checkpoint: `docs/journal/2026-12-22-psi-closure-decay.md`.

- `harness/src/main.rs`: `census` (default) reports descents, translation pieces and merge bits for Ψ_m, Ψ_m², Ψ_m⁴, LF_m, LF_m², the literal-pair monotonicity assertion, and k-order gather line traffic; `contract` learns one static byte partition on blocks 0–116, applies it to all blocks, checks the contracted tour byte-for-byte against the original from three start rows and counts gather lines.
- `output-wikidata-233-open.txt`: census output. `output-contract-wikidata-233-open.txt`: contract-mode output.
- Run from the repository root with `corpora/wikidata.bz2` (sha 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915); `build_open_state` is copied from `research/explorations/mathematical-sourcing-2026-12-20/harness`.
- No production code, no timing claims: ns per row is unmeasured here.
