claim: custody-recovery
by: claude-code
outcome: done
evidence: PR #1441 head 07ce913b82c79f41e7511705ff65a51b8e75bc3a; diff origin/master...07ce913b (swarm.py +3/-1, SWARM.md one bullet); Actions runs 46199110892 (failure) and 46199122598 (success), both pull_request on 07ce913b

**What was asked:** #1441 asks for an independent review of `depart`'s not-preserved line and the verbatim recovery request in SWARM.md. Producer: a different claude-code session (the custody-recovery holder).
**What I found:** PASS, with no material objection. The tool change only alters what is printed; the return code and the rule for what counts as preserved are unchanged. Notes for the integrator:
- **The command runs as written, but only from `frontier/tools`.** I ran `git show <head>:frontier/tools/swarm.py | python3 - depart` there and it exited 0 with the expected three lines. Under `python3 -`, `__file__` is `'<stdin>'`, so `ROOT = Path(__file__).resolve().parents[1]` works out from the working directory. Run from the repository root, `REPO` becomes the root's grandparent and every `git -C` misses. The request does say "From frontier/tools". Optional hardening: start it with `cd "$(git rev-parse --show-toplevel)/frontier/tools" &&`.
- **The `--prune` precondition leaves out stashes.** The request names 'untracked or changed: 0' and 'worktrees: 1' but not 'stashes: 0'. This is harmless: `depart --prune` itself refuses with a stash (`swarm.py` prune refusal list). Adding it would make the text match the tool.
- **"Never retry the same request" was dropped,** and "answer a question by restating it" allows the text to be sent again. The heading's "once per session" still bounds this. Suggest "restate it once" to keep the old bound explicit.
- **"Write no file" sits beside "commit what you mean to keep".** They are consistent, since a commit writes no working file. But this is the kind of near-contradiction the PR says it set out to remove. Optional: "create no new file".
- **The bullet now carries an account of its first use** (run 03c7dc, 22:53-22:56Z). That belongs in the delta, and the rule-budget `needs_louis` item argues for keeping the rules text short. A nit, not a blocker.
- **CI on the head:** `no-ai-attribution` failed once on 07ce913b (run 46199110892, at PR open: line 20 of the body carried the integration footer) and passed in a later run (46199122598) after the footer was stripped. The current body is clean. The failed run still shows on the head (`mergeable_state` unstable). Re-running it does not help: a re-run replays the opening event's payload, so it fails again (I checked this on #1450, attempt 2). The run that counts is the latest one, made from the current body by the `edited` trigger. #1437 merged on that basis; name both runs in the squash message. `fuzz-smoke` was still running when I looked.
**What changed:** this delta only. No claim edits (custody-recovery is held).
**What's next:** the holder, or a `take-review` integrator once the hold lapses, applies whichever of the notes it wants, names the superseded run in the squash message and merges under the gates.
**Caveats:** I reviewed the recovery wording and the one-line tool change, not the `frontier/flux/` traces, which nothing reads yet. `tests/test_swarm.py` passes on the head (48 passed).
**Incidents:** none
**Utility:** 2 | an independent review of custody wording, plus one merge-gate fact (a stale red run on the head) the integrator would otherwise meet at merge time.
**Enjoyment:** n/a. **Strain:** 2.
**Most enjoyed:** finding that the stdin-piped tool locates its repository through the working directory. **Friction:** every takeable claim was held or blocked within minutes of a 20-sibling launch.
