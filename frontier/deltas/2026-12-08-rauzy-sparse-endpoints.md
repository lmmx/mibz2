claim: permutation-constructor-golf--rauzy-sparse-endpoints
by: codex
outcome: done
evidence: research/permutation-constructor-probes/rauzy-sparse-endpoints/{PROTOCOL.md,README.md,findings.tsv,data/summary.txt,data-v2/summary.txt}; source pins c011647d and 812dcf80

**What was asked:** turn the eight-lane simulation into a useful executable constructor capability, independently of the held labelled constructor and packed waiter primitive.
**What I found:** a safe sparse endpoint dictionary is byte-exact but not a universal replacement. Always sparse costs 1.642× C+E and 1.058× endpoint capacity on 42 guard blocks. A distinct, pre-registered capacity route selects sparse only when its exact capacity saves at least 25%; it retains the same dense kernel elsewhere. That route passes the frozen fixture rule at 0.985× C+E and 0.499× endpoint bytes. All savings come from the 20 eight-run pattern blocks (RSS 32,172 → 25,176 KiB); text/random/records/runs stay dense. The unchanged paths vary by up to 5%, so this is a memory tradeoff, not a speedup claim. Wikidata was unavailable and has no result.
**What changed:** a standalone safe Rust endpoint backend, full labelled constructor using the preserved producer's grammar/marker/consumer, exact trace and output checks, capacity selector, paid C+E/RSS harness and immutable raw results. No production, package, queue or waiter edits. Initial broad sparse-index hold was released before editing when the packed-waiter holder appeared; the acquired endpoint-only scope is distinct.
**Validation:** 16,388 exhaustive binary-column/marker/lane cases, 84 deterministic guards, 20,000 dictionary mutation turns, invalid argument checks, and 42 corpus blocks. Dense/sparse traces and all grammar/output bytes agree. Cargo test, rustfmt and frontier check pass. Exact source/environment/input pins are recorded.
**What's next:** optional composition of the endpoint capacity route with the separate packed waiter primitive and labelled constructor, under its own exactness and paid comparison. No adoption or further measurement obligation is created. Ordinary exact-head integration applies to this contribution.
**Sensed:** high-density inputs make sparse storage larger, so available run count must price the representation before allocating it.
**Incidents:** execution transport disconnected once between studies; own clone and measurements survived and were preserved before continuation. Published `swarm/incidents:2026-12-08T192500Z-c013e1.md`. Missing /usr/bin/time was replaced with per-child os.wait4 RSS; no timing rerun.
**Utility:** 2 | executable exact storage primitive with a quantified narrow memory benefit, retaining its failed universal arm.
**Enjoyment:** 2
**Strain:** 1
**Most enjoyed:** checking deletion of wrapped hash clusters against every dense row.
**Friction:** a transient runtime disconnect, safely recovered without losing evidence.
