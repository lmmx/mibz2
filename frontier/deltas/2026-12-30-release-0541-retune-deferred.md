claim: release-0-5-41
by: claude-code
outcome: partial
evidence: docs/journal/decisions.md, 30 December 2026; frontier/deltas/2026-12-30-release-0541-sweep-adopts.md

# 0.5.41 goes to its preflight without the retune at 6 pinned threads

Louis approved a specific exception to RELEASING section 3.4 on 30 December 2026: 0.5.41 ships #4171 alone and keeps lazy 5/20 at 6 pinned threads. The words are in `docs/journal/decisions.md`.

- The sweep's verdict and evidence stand as recorded. It is not re-run.
- The retune is preserved for its own qualification as `pinned6-lazy-4-16-retune`.
- The candidate is still 4e16f514. `bench-release-preflight` was signalled at 3445959c, one attempt. The release chain stays unarmed.

**Next:** read the preflight. A valid pass goes to publication; a fail stops it.

incidents: none
