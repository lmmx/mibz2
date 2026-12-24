# Map part "literature": exact inverse-BWT results whose work scales with compressed structure

Status: SKELETON (in progress, build-free). Owner: literature mapping agent, round 0.

Question: which published results could give an exact inverse BWT (runs + primary row + n + CRC ->
n output bytes) whose charged work scales with compressed structure (r, a parse/grammar size, cycles)
and could beat ~0.75 ns/output byte including construction, on our parameters
(n ~ 9.0e5, r ~ 6.5e4, sigma ~ 100, 64-bit words, ~900 KB output, L2 256 KB, L3 20 MB)?

Plan: (1) parameters + budget arithmetic; (2) one entry per result family with exact citation,
core result, cost on our parameters, verdict (applies / applies with changed premise / does not
apply); (3) cross-links to tested premises (BRIEF.md section 4); (4) decision summary.
