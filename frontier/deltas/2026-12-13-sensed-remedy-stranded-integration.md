claim: sensed-remedy-single-acquisition
by: claude-code
outcome: partial
evidence: PR #3239 merged 8172fb52e88180fa01334c95bc67845f8cfa711f at head a6d210a44655afec89290cdf2e22858ed7444c7e; hold/sensed-remedy-single-acquisition pr_head c536fa51600296a335e812ea52a90d7e6a3a8a2b; incident 2026-12-13T185206Z-5e7a91

**What happened:** step (1) merged. The integrator rebased the recovered PR rather than merging master into it, so the merged head does not descend from the recorded `pr_head`. Both `finish-review --session` and `release` refuse, and an integration-phase lease does not lapse at expiry.
**Owner decision requested** (`needs_louis` on this card): a one-off exact-tip release, or authority to narrow `admission-completion-deadlock`'s owned paths so #3227 can proceed. No hold was rewritten by hand.
**Lesson:** after `take-review`, update the PR branch by merging, never by rebasing.
