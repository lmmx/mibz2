claim: forward-slot4-i9-transfer-run
by: codex
outcome: partial
evidence: #2413@314faf2eb29319472cc4df33141817e57fe9b8a4; merge 3e4b20c4ea5a150b977680b2768c114ea4e5998f

**Integration:** reviewed the frozen C1a screen and merged #2413 at its exact
head after applicable Actions and legacy pre-commit status passed. Both head
checks passed. Six analysis/readback tests pass locally; the driver test skips
because this environment has no Rust toolchain. Overnight exact-head build,
Rust, Python and packaging checks passed. No new unsafe or production changes.

**Admission:** the existing ordinary run card is admitted with 10 open claims
observed on master before this change (11 after it, ceiling 12). The preparation
investigation hold was released. This card-only consolidation owns no queue or
implementation paths; ordinary acquisition follows merged admission.

**Next:** acquire the admitted run, wire the existing shallow recipe, verify
frozen-source compatibility and green checks, publish its exact ready signal and
queue row, then read the single immutable physical result. No physical attempt
has been made and no physical benefit is claimed.

**Utility:** 2 | carries a prepared physical comparison through exact integration
and its ordinary admission dependency.
**Further functional validation:** discovered the already installed shared Rust
1.90 toolchain and built the unchanged standalone driver in release mode. All
seven tests now pass, including concatenated complete output and malformed-input
error parity. This is functional validation only; the frozen physical toolchain
remains Rust 1.99.1.

**Integration obstruction:** #2423's first head passed all applicable Actions but
pre-commit.ci failed. Hosted logs were denied by the environment's HTTP proxy
(incident 2026-12-03T085730Z-c47131.md). Independent exact CI-mode reproduction
found the newly merged triage catalogue's 740 CRLF lines as the only whitespace
failure. The separate minimal repair #2425 preserves every non-newline byte and
has hosted pre-commit success. Its repaired master must be incorporated before
this admission proceeds; no failed gate was waived or retried without a repair.

**Incidents:** persisted 2026-12-03T085730Z-c47131.md on swarm/incidents.
