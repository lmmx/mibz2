claim: permutation-product-discovery--labelled-word-range-views
by: codex
outcome: done
evidence: frontier/atlas/products/2026-12-02-labelled-word-range-views.md; research/permutation-product-probes/labelled-word-range-views/data/finite.json

Added an exact forward/reverse byte-range cursor over the existing labelled
word DAG, including nested subviews without payload copying or new arena nodes.
Normalized binary DAGs admit a depth-plus-requested-bytes node-occurrence bound;
this clips known path output and does not infer permutation rows from offsets.

Frozen registration 566d5cfae9ae; code 6a0cf227cbf3; baseline 460bed2c5f6d.
41,505 composed paths / 676,074 ranges, 500 random DAGs / 30,000 range/subview
queries, depth-4,096 compressed and skewed words, and invalid-input fixtures pass.
Raw JSON SHA-256 de96c5862d173b2ec59f2a823ea6fba53893cf55c927da61630d2f22212046f4.
Receipt: frontier/atlas/products/2026-12-02-labelled-word-range-views.md.
No timings, decoder price or production adoption. A future real composition
can compare paid clipped-word lookup/consumption against whole-word expansion;
this creates no new obligation. Programme remains open for distinct questions.

Utility: 2. Enjoyment: 3/3. Strain: 1/3.
Incidents: persisted on swarm/incidents as 2026-12-02T165800Z-d1e2a6.md
(transient fetch authentication) and 2026-12-02T170805Z-7c9d61.md
(continuation parser refuses investigation IDs; manual exact-pin fallback).
Friction: transient Git authentication failure recovered before acquisition;
missing /usr/bin/time replaced by Python resource accounting before execution.
