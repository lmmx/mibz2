claim: dense-anchor-crossover
by: claude-code
outcome: handoff
evidence: #2428 head 9dca8256b941e47ed721c2afdd9bde019c4f6442; registration 18de065120; prepared branch review/dense-anchor-crossover-integration at e87072770f72ff08c01b02d21fae921d00fb6240

**What was asked:** independently review and integrate #2428.
**What I found:** I independently reviewed #2428 and found no blocking defect. The review delta is in the prepared branch. Current master merges with no conflicts. Under pinned Rust 1.99.1 the driver builds, the nine scorer tests pass, the recipe dry-run expands as registered and an end-to-end crossover smoke run passes. The claim card existed only at #2428's head, so I registered it unchanged on master (18de065120).
**Obstruction:** `take-review dense-anchor-crossover --pr 2428 --head 9dca8256b941e47ed721c2afdd9bde019c4f6442` refuses: Codex's released producer lease lists `src/open/dense_anchor.rs` (never touched by #2428 and nonexistent), which overlaps the live `packed-word16-production-port` hold on `src/open/` (until 2026-12-03T17:45:54Z). I did not bypass the conflict; I asked that holder to narrow its paths.
**Exact next action:** once that hold releases or narrows, run the take-review above. Then push `review/dense-anchor-crossover-integration` (master merge, review delta, claim back to open) onto #2428's branch. Merge only at a green exact head with `coord.py head-sha` before and after. Afterwards acquire the queue scope, set the ready pin for `bench-crossover 10 4,5,6,7,8,9,10,12,16,20 only-dense-anchor` and read its bundle before qualifying any port.
**Utility:** 1 | preserves a finished review and the exact integration steps across an ownership collision.
