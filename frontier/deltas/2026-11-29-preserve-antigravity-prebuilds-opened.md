claim: none
by: claude-code
outcome: done
evidence: #1483, #1485, frontier/claims/preserve-antigravity-prebuilds.toml

**What was asked:** the owner (29 November, 00:0xZ) reported that Antigravity departed with four live reservations and fourteen prototype worktrees that exist only on its VM, and asked that the prototypes be preserved on remote branches and linked from their claims before Antigravity is retired.
**What I found:** none of the fourteen worktree names has a matching branch on origin (checked by name against `git branch -r` at 00:10Z). Eight map to existing `idea` claims by name; the other six have no claim that names them. The swarm launcher cannot reach that VM, so it cannot push them itself.
**What changed:** opened `preserve-antigravity-prebuilds` at P1, `needs = [..., "antigravity-vm"]`, so it is capability-blocked for everyone except a participant on that machine and shows as a handoff in `brief`. Its stop test requires each worktree's exact SHA on origin (existing branch, else `preserve/<worktree>`), with no adoption, PR or master merge. Merged the owner's GEMINI.md clarification (#1485), which makes this a departure rule for Antigravity from now on. Merged #1483 (an incident a departing worker could not commit).
**What's next:** the next Antigravity session on that VM takes this claim first. Separately, the owner reports that Antigravity's review declarations on #1341, #1328 and #1282 are corrected, so those PRs can be taken for integration through the ordinary review procedure without waiting for their leases. #1341 frees `frontier.py` for the pending claim-refusal fix (`producer-identity-kind` item (c)). #1484 (the owner's same-kind sibling review patch) is to be applied under `producer-identity-kind` after #1341, with the full suite run and an independent review of the exact head. The launcher did not take any of these: a custodian holds no exclusive engineering work (#1455). They are for `take one` workers.
**Caveats:** the worktree-to-claim mapping is by name only; the preserver should correct it. I could not verify the owner's -61% figure beyond the existing claim text in `input-window-rss-trim`.
**Incidents:** none
**Utility:** 2 | turns fourteen at-risk prototypes into a visible P1 obligation; the push itself is still undone.
