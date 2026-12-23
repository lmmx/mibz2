claim: release-0-5-28
by: claude-code
outcome: partial
evidence: owner waiver docs/journal/decisions.md (this PR): `release-preflight-waiver: bb6d710c4fd85d3ce86f38f2e301868ea7b6a72a ea0bbacc1cbfcb5c03529b6dd688798c67143fc4`; frozen preflight VALID FAIL verdicts in 2026-12-15-release-0-5-28-preflight-fail.md (20T 1.0150) and 2026-12-15-release-0-5-28-preflight-2.md (12T 1.0590)

**What was decided:** Louis authorised the RELEASING §3.5 owner waiver for 0.5.28 at the exact pin bb6d710c against py-0.5.27, covering both measured, non-replicating high-thread Wikidata regressions. Both frozen VALID FAIL verdicts stand; no third preflight and no revert. This clears `needs_louis` and returns the claim to open.
**What's next:** `release_preflight.py verify --expected-head <master head>` (owner exception), then Deploy Release (patch 0.5.28), then curated release notes disclosing Wikidata 20T +1.50% and 12T +5.90%, then verification on crates.io, PyPI and docs.rs, then the History follow-up. In parallel: independent B5 reviews of #3399 and #3397; after publication, integrate #3405 and #3399 (continuation decoder-composition--u8-handover-production--merge) towards 0.5.29; repair #3402's validity rule before data; recover direct placement afterwards.
**Incidents:** none
