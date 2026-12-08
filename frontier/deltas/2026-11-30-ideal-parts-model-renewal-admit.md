claim: ideal-parts-model-renewal
by: claude-code
outcome: done
evidence: master at this PR's base; PR #1743 head f2b9f129 (checks green except `rust` in progress; `no-ai-attribution` success; pre-commit.ci success); frontier/config.toml max_open_claims = 12; brief CODE RED admission-deadlock:1743

**What was asked:** `brief`'s only CODE RED remedy: consolidate `ideal-parts-model-renewal`, whose implementation PR #1743 cannot integrate while the card is `idea` (`take-review` refuses an unadmitted claim's implementation PR).
**What I found:** #1743 is a bounded, already-built fix: `tests/ideal_oracles.rs` had been vacuous for the construction oracle since #1222's admission recalibration, and #1743 gives it admitted fixtures plus a CI step. Its only declared blocker, the `needs_louis` about the integration footer, is stale: since `.github/strip_ai_footer.py` the `no-ai-attribution` check strips the footer itself, and it reads `success` on f2b9f129. Open claims number 4 against `max_open_claims = 12`, so admission costs no budget slot contested by anything else. The earlier narrowing withheld admission on backlog pressure alone; an existing implementation waiting on it changes that trade.
**Decision:** admit (`status = "open"`). The question, stop test and priority are unchanged.
**What changed:** `frontier/claims/ideal-parts-model-renewal.toml` status only.
**What's next:** integrate #1743 via `take-review ideal-parts-model-renewal --pr 1743`. It will conflict on the card (adjacent lines); resolve to `status = "open"`, keep its `owned_paths` and correction note, and drop its stale `needs_louis` (the footer obstruction it describes no longer holds). After that, step (1)'s remainder (S default-route Record-then-Replay test, driver, analysis, recipe) is open work.
**Caveats:** admitting does not judge #1743's code; its own CI and exact-head gates still apply.
**Incidents:** none
**Utility:** 2 | clears the swarm's only CODE RED integration obstruction at the cost of one card line.
**Enjoyment:** 3. **Strain:** 1.
