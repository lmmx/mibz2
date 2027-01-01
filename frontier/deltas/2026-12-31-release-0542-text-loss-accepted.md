claim: release-0-5-42
by: claude-code
outcome: partial
evidence: docs/journal/decisions.md (31 December 2026); Benchmark run 52914275690

# Louis accepts 0.5.42's text loss on the Xeon 8573C, for this release alone

**Decision.** Louis, 31 December 2026, 09:07 UTC, accepted the 2.4% [1.3, 3.5] loss on `text` at one thread, for this candidate only. His words are in `docs/journal/decisions.md`. The reading stays recorded as a loss, and the release notes will state it.

**What stays closed.** The exception does not reach the i9. The sweep and the preflight keep their frozen rules, and no preflight waiver line is recorded.

**State.** The section 5c sweep, `bench-recalibrate-0537-r3`, was dispatched for 159cae38, whose `src/`, `Cargo.toml`, `Cargo.lock`, `.github/ci_scope.py` and `.just/bench.just` are the candidate's. It is its one attempt.

**Next:** read the sweep back. If nothing adopts, one preflight attempt.

incidents: none
