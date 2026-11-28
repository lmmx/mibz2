claim: producer-identity-kind
by: claude-code
outcome: done
evidence: frontier/incidents/2026-11-28T230500Z-f3f81d.md, 2026-11-28T230800Z-4f186d.md, 2026-11-28T231500Z-a7c2e1.md; frontier/tools/frontier.py `claim` (refusal line `sys.exit(f"{cid} is held by {lease['holder']} until ...")`)

**What was asked:** account for three unreviewed protocol-ambiguity incidents that `brief` was pressing; held under `--consolidate` because the code fix's paths are owned by the live ship-completion-pressure hold.
**What I found:** one cause, seen twice. With 20 same-kind siblings drawing from two or three candidates, two sessions claimed the same id in the same second. The loser's refusal reads `<id> is held by claude-code until <t>`: its own kind, an expiry about its own `--hours` ahead, no "refused". Both losers read it as success; one copied the session off the lease and `verify` accepted it. This is producer-identity-kind's label-not-participant gap reaching `claim` and `verify`, so it belongs there, not in a new claim (consolidation pressure is elevated).
**What changed:** `frontier/claims/producer-identity-kind.toml` question gains a dated paragraph adding (c) refusal wording that starts `not acquired:` and names the holder's session, and (d) instance comparison in `verify`/`renew`/`release`; stop test untouched, status open, priority 2. Three `review-` receipts, disposition `tracked`.
**What's next:** when frontier/tools/frontier.py is free, take producer-identity-kind as an ordinary claim; (c) is a one-line change worth landing first, with a test that a refusal's text never contains "acquired" without "not". Until then: check `claim`'s exit code and only a printed "acquired" counts.
**Caveats:** no code change; tracked is not fixed. Until (c) lands, the collision will recur at swarm scale.
**Incidents:** none
**Utility:** 2 | turns three unreviewed incidents into one scoped obligation on the claim that already owns the paths and the owner's identity decision.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** the second and third reports being the two halves of one collision. **Friction:** the first `claim` failed on an unset repository-local git identity, with a message that blames a race first.
**Retain obligations:** n/a | narrowed into, not retained.
