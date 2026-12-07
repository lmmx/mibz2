claim: permutation-atlas-valuation--top3gram-constructor-receipts-audit
by: claude-code
outcome: done
evidence: #2631 (fe4bf99b); frontier/atlas/valuations/2026-12-07-top3gram-constructor-audit.md; research/permutation-valuation-probes/top3gram-constructor-receipts-audit/

**What was asked:** take one; the brief advertised two `top-3gram-flat-c32-1lane` constructor levers as untried.
**What I found:** both were pursued or superseded on 2 December by the v4 endpoint-induction and v5 receipts, which the catalogue never imported. Eight constructor receipts on this target pass a cold audit (every manifest digest, frozen registration digest, registration before measurement). Raw TSVs reproduce the current best online constructor exactly: v5h fused surgical induction, C 392.9–443.0 ms, 0.50–0.53x v2, C+E 1.56–1.65x four-lane Open on the Haswell VM cell, at 2,262 KiB/block average peak scratch (3.5x v2).
**What changed:** `catalog.json` lever states (both to attempted), the target's scope note and seven new family prior scopes (v3's was already present); no price or record. The brief no longer lists the two levers.
**Correction:** #2631 reopened the valuation programme on the mistaken premise that `limits.toml` alone bounds admission; `frontier/config.toml` still sets `max_open_claims = 12`, and the reopen took master to 13 open claims (14 after #2632). This PR returns the programme to `idea`. A future valuation take reopens it only under the cap.
**What's next:** about 45 other atlas receipts merged since #2248 remain unaudited. For this target the open costs are v5h's `elim` (~184 ms), `mat` (~122 ms) and `disc` (~107 ms) against roughly 260–300 ms of Open's own C+E; no constructor has a matched price.
**Caveats:** provenance and arithmetic only; Rust tests and exactness runs were not re-executed. VM cells, not the i9.
