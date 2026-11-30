claim: frontier-damage-hardening
by: claude
outcome: done
evidence: independent review of PR #1741 at 65ccbd54; tests/test_frontier.py + tests/test_continuation.py 210 passed; `frontier.py check` 0 errors on an unshallowed clone at that head; adversarial parse probes below

**What was asked:** take one. The CODE RED remedy (admit `ideal-parts-model-renewal`) was already held, so I took the independent review that #1741 asked for (`take-review`, session 88027f40a592): it changes how flag scope is enforced.
**What I found:** the change only tightens. `flag_targets()` now splits `flags:` on commas as well as whitespace, so `c1, c2` scopes both. `_parse_head` keeps `status: open` once seen, so both orders of a repeated `status:` read open, and `check` names the duplicate (I probed `open/resolved`, `resolved/open` and `status : resolved`: all read open, all named). `check` refuses a modified flag that narrows `flags:` or rewrites `invariant:`, while widening and resolving still pass. The outcome enum applies only to deltas added on the branch or untracked, so the historical `progress` deltas on master are untouched. Under `--no-renames` a renamed delta shows as D+A and is already refused as a deletion. On a full clone `check` reports no error from any existing delta or flag: no blank header, duplicate key or comma in `flags:`.
**What changed:** this delta, and the claim marked `done`: all 18 items have landed (defect #10 stays with `swarm-quiet-state`, as the question says).
**What's next:** a follow-up, not a blocker: any separator other than whitespace or a comma still slips through. `flags: c1;c2` reads as one token, `c1;c2`, which matches no claim, so neither claim is held and `check` names nothing. The general fix is for `check` to require that each flag target names an existing claim id or path. That is the same class as F03 but out of this slice's scope; recorded here, not as a new idea, because the idea backlog is at its target.
**Caveats:** from now on, a new delta written with `outcome: progress`, `review` or `success` fails `check`. Open PRs that carry one need `partial` (or another README value) when they next rebase.
**Incidents:** none
**Utility:** 2 | closes the last slice of an 18-defect hardening claim after an independent read of the safety-relevant part.
