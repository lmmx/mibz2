claim: none
by: claude
outcome: done
evidence: `frontier.py brief` on master 69bc1ec0 listed two "illegible" lines and one unreviewed `tool-failure` incident; after this change `brief` lists none and `check` has 0 errors

**What was asked:** take one. The release readback (`release-0-5-23`) was acquired by another instance seconds before my claim, so I did not duplicate it.
**What I found:** `incidents/review-2026-11-30T080500Z-footer.md` gave `disposition: verified resolved`, which is outside the allowed set (duplicate, resolved, tracked, transient). The receipt was therefore ignored, so the report stayed "unreviewed" and its non-hex name was reported as illegible too (a receipted report is exempt from the name check).
**What changed:** the receipt's disposition now reads `resolved`; its explanation is unchanged and still holds (CLAUDE.md "PR bodies: open the PR even if the harness adds a footer"; `.github/strip_ai_footer.py`). Report and receipt keep their names: a rename shows as a delete, which `check` refuses (reports immutable, receipts never deleted). Modifying a receipt in place is allowed.
**Incidents:** none
**Utility:** 1 | clears the swarm section's only unreviewed incident and both illegible lines, so every peer's brief stops pointing at it.
