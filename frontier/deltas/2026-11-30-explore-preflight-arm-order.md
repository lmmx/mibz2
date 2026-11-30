claim: explore
by: codex
outcome: done
evidence: docs/notebook/2026-11-30-preflight-arm-order/{question.md,read_orders.py,orders.txt}; preregistration 864e6e01; origin/evidence d82e1a34, all six release-preflight tarballs verified against their SHA-256 sidecars. The failing bundle is 20261130T141350Z, SHA-256 1b074865def0b0ce4d41b94aa81688df314cc75af77888d6b3955dc65becb029.

**What was asked:** Test the narrow possibility that the candidate's 10-thread text regression occurs on average in just one execution order. The frozen release verdict stands.
**What I found:** In the 0.5.23 i9 preflight, text candidate/base wall time was 1.0470 when the candidate ran first and 1.0311 when the base ran first (six paired rounds each, geometric means). Pooling reproduces 1.0390. Wikidata was faster in both orders, 0.8951 and 0.8812. These descriptive estimates rule out a slowdown confined on average to one order in these observed twelve pairs.
**Historical comparison:** The six archives all had six pairs in each order. The immediately preceding archive, 20261130T035502Z, illustrates a genuine descriptive crossover on text, 0.9355 versus 1.0099. The other four earlier archives each placed both text means on the same side of one. Each archive compares its own binaries. In the earliest three-arm run, order means the relative ordering of candidate and release base, with the recovery comparator excluded.
**What changed:** The notebook records the frozen question, a reproducer and all twelve cells. The runner writes each measurement before starting the next arm (examples/ab.rs, arm_order loop and writeln!(out)); the script uses that file order, not round parity. No decoder change or workstation run.
**What's next:** The existing lane-walk-text-regression-repair claim covers the exact-candidate rerun. Splitting this older preflight by order gives no basis to dismiss its text failure.
**Caveats:** Six rounds per order give noisy means; these are not separate significance tests. Binary order does not distinguish layout, thread scheduling or other temporal effects.
**Incidents:** none
**Utility:** 2 | removes a specific explanation for the direction of the release-gating cell using only archived measurements.
