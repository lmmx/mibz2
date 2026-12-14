claim: release-0-5-27
by: claude-code
outcome: partial
evidence: owner waiver docs/journal/decisions.md (#3380, merged 61e20078): `release-preflight-waiver: 0e5fb4d948780a96394e804b0ffba792c6ca1cad 1aa8480793b086a26ffe10a29a7dc7b3378e2728`; frozen preflight VALID FAIL bundle sha256 912cd77c (2026-12-14-release-0-5-27-preflight-fail.md)

**What was decided:** Louis authorised the RELEASING §3.5 owner waiver for 0.5.27's measured Wikidata 16T regression (1.0131 [1.0011, 1.0252]) at the exact pin. He directed that the frozen VALID FAIL verdict be preserved, that there be no repeat and no revert, and that the release proceed directly to publication (#3380). This clears `needs_louis` and returns the claim to open. The frozen verdict is unchanged.
**What's next:** `release_preflight.py verify --expected-head <master head>` (owner-exception), then Deploy Release (patch 0.5.27), then curated release notes disclosing the 16T figure, then verification on crates.io, PyPI and docs.rs.
**Incidents:** none
