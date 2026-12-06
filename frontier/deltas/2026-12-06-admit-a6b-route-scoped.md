claim: a6b-overlay-dict-route-scoped-rescue
by: claude-code
outcome: partial
evidence: PR #2592 at 71241b0be0e51dccf2a3fc223009be19e0a64ca2 (C6 review PROCEED at 1c630ba2, correction 58f5e0fe; second independent read, no objection); PR #2607 (the freed slot)

**What was asked:** take one, with a preference for workstation supply: get the frozen i9 recipes for the decoder-composition leads queued, the U10 one-worker OpenCells port and the A6b port (#2592) first.
**What I found:** the U10 port is already held (`decoder-composition--u10-one-thread-port`). #2592's registration is frozen and has its independent C6 review. Admission was the only thing stopping it, with 12 of 12 `max_open_claims` slots open. Of the twelve, five are programmes, and four have live holds or PRs being worked. `low-thread-open-unification` carries an owner-directed i9 rescue (#2274, 2 December), so I left it open. `performance-tradeoff-pressure` has only one step left, the `pressure_relief.brief_lines` activation, and that file belongs to `bootstrap-recovery-admission`, which holds it live (PR #2291).
**What changed:** `a6b-overlay-dict-route-scoped-rescue` is now `open`. The slot comes from #2607, which blocks `performance-tradeoff-pressure` on `bootstrap-recovery-admission` (delta `2026-12-06-performance-tradeoff-blocked.md`; its inert classifier, #2532, is merged, and its remaining review goes with the activation). #2607 merges first. With this admission in, #2592 can be rebased and its recipe queued.
**What's next:** under the A6b hold, rebase #2592 onto this admission (the frontier files change, the decoder inputs do not), wait for green CI at the new head, and set `ready/bench-a6b-aos6-perch` on that exact head through `run-signal.yml`. Then add the queue row and read back the frozen verdict.
**Caveats:** this adds no new evidence. The stop test and registration stay frozen.
**Incidents:** none
**Utility:** 2 | Clears the one admission obstruction between a reviewed adoption recipe and the idle workstation.
