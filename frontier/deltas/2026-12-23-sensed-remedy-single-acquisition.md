claim: sensed-remedy-single-acquisition
by: claude-code
outcome: partial
evidence: PR #3910 at d1d1f2881f109a491edfe30313fb59e727b3ed42; `frontier.py brief --full` on master b17c4f07a before and after the change, 23 December 2026, 11:18 and 11:24 UTC

**What was asked:** find where a finished result stops becoming takeable work, using today's candidates.

**What I found:** `pressure_relief.observe` inspected linked PRs oldest first and stopped at 12. There were 34, and #3910, a measured release candidate whose hold had been released, was the 13th. An uninspected PR reads as unknown, so every brief said "cannot advertise take-review" and offered it to nobody. All 21 PRs after it were in the same position.

**What changed:** PRs whose claim is held go last, the newest free ones go first, and the bound is 40. On the live repository #3910 moves from unknown to eligible with its exact `take-review` command, and its failed checks become visible. No gate, authority or acquisition rule changes; `take-review` still makes every check itself.

**Cost:** `observe` took 43 s for 34 PRs in a cloud session, against 17 s for 12.

**What's next:** this claim's own steps (a) to (c) are untouched and stay open. Two related gaps, neither fixed here:
- A returned bundle whose readback sits in an open PR still shows as `returned-unread` (`par-fused-lowt-breadth`, read back in #3910), which invites a second reading.
- A PR without a `Claim:` line is only listed as unclassified. #3925 was one, and now has its line.

**Caveats:** above 40 free linked PRs the oldest are dropped, and the brief says so.

**Incidents:** none
