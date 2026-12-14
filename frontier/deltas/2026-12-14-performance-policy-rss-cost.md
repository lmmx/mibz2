claim: none
by: claude-code
outcome: partial
evidence: owner decision 2026-12-14 "peak RSS is a resource cost to weigh; throughput takes precedence" (docs/journal/decisions.md); PERFORMANCE-POLICY §2 rule 4; motivating case #3294 / #3255 (0a276e1a)

**What happened:** at the owner's direction, PERFORMANCE-POLICY §2 rule 4 is amended prospectively. Peak RSS is a resource cost weighed against throughput, not a veto. Growth beyond 10% triggers reporting and proportionate assessment. It is accepted by rule when the change has an established primary wall-time gain anywhere under rules 1–2 (not necessarily in the cell where memory grows), its allocation is bounded, and the absolute growth is at most 64 MiB per process. Larger bounded growth is weighed by the integrating author. Unbounded growth, and anything not memory-safe under §1, is still refused. The former accepted-by-rule path required a ≥5% primary gain in the same cell, with growth at most twice it; that requirement is removed. Memory safety (§1, B5), correctness, primary wall-time safeguards and frozen verdicts are unchanged.

**#3294:** the owner accepts whole-output first-touch's measured RSS growth (11–14%, about 3–4 MiB, on `text` 4T and `random`), subject to verifying the absolute cost and bounded allocation. No size restriction or further optimisation round is required. Review R1 (a 20-thread cell) still applies. The direction was relayed verbatim to every peer of run 20261214T001920Z-157181 at about 00:45Z.

**Still to do (implementation, not documentation):** `frontier/tools/performance_tradeoff.py` reports any rss > 1.10 (`RSS_GUARD`) as a hard "memory guard"; adoption scorers that encode the former rule 4 do the same. Both must implement the amended rule: classify growth meeting the accepted-by-rule clauses as acceptable, report other bounded growth for weighing, and block only on unbounded growth. This is carried by the existing `performance-tradeoff-pressure` claim (owned paths include `performance_tradeoff.py`) and by each production-admission author for their own scorer. Frozen experimental scorers keep their verdicts; production admission is separate.

**Review:** a change to the standing acceptance rule needs one independent review by a different agent (RULES C6, O2), and the owner asked for it. Pending at PR time. Drafted by the custodian of run 20261214T001920Z-157181.
