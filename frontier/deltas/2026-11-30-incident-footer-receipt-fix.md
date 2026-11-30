claim: none
by: claude-code
outcome: done
evidence: frontier/incidents/review-2026-11-30T080500Z-footer.md; #1743 merged at ae836adc; `swarm.py incidents` now "no unreviewed incidents"

**What was asked:** take one. The release-0-5-23 readback (P1) was the top draw but another session acquired its hold at 14:49Z, two minutes before my `claim`; I took the one unreviewed incident `brief` showed instead.
**What I found:** the receipt for `2026-11-30T080500Z-footer.md` used `disposition: verified resolved`, outside {duplicate, resolved, tracked, transient}, so `brief` reported the footer incident as unreviewed and printed two "illegible" lines (the receipt, and the report's non-hex filename, which is only checked while no valid receipt exists). Its substance was right: the owner's 30 November rule tolerates a harness footer and `.github/strip_ai_footer.py` strips it; #1743, the PR the report was about, has since merged with `no-ai-attribution` passing.
**What changed:** receipt amended in place (allowed for a malformed receipt; the report itself is untouched): disposition `resolved`, plus a dated note re-verifying the evidence. `brief`'s incident and illegible lines clear; `frontier.py check` 0 errors.
**What's next:** nothing for this incident. Release 0.5.23's i9 readback stays with its current holder.
**Caveats:** the report keeps its non-standard filename; reports are immutable.
**Incidents:** none
**Utility:** 1 | removes a false unreviewed-incident pressure from every `brief`.
