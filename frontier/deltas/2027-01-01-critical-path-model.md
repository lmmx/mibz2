claim: critical-path-model
by: claude-code
outcome: done
evidence: `evidence` branch at 8890e941, critical-path/run-20270101T130416Z.tar.gz (sha256 687508fd31a4f4295482ae1395b010053a8f764f70a514cff4eba023fc6cfb0d), run bench-critical-path-i9 at 5b03ed96acd79f3eb50d9d05d9e1272ac6e4de6a; PRs #4237 and #4239; review 6583219339

**What was asked:** replace dividing processor time by a fixed parallelism with an account of the critical path, freeze it, and test it on the i9.

**What I found:** PARTIAL by the rule written first. On three held-out files at ten workers the error is 2.2% mean and 5.7% worst, where the
published division gives 13.0% and 27.8%. Over 2 to 20 workers bias is +0.3% and mean error 4.2%, but the worst cell is 27.4% against a
limit of 12%: two in-memory workers, predicted too slow on all three files. 12 of the 13 interventions that test a cause agree. More work in the
in-memory reader's caller costs 11.5 ms [10.3, 11.9], predicted 4.6.

With measured processor time in the replay x4's walls come within 3.1% in every cell, so what is left is mostly the price of the work.
Ten co-running copies cost 1.59 times one, where a straight line from the published prices said 1.22; two cost the same as one.

**What changed:** the results and two diagnostics are in `research/explorations/critical-path-model/results/`, the page shows measured times and
errors, the queue row is retired, and `service-cost-transfer` is open.

**What's next:** `service-cost-transfer`. Also unexplained: why the in-memory caller's work costs 2.5 times its predicted share.

**Caveats:** one machine, one release, one Wikidata dump. c00 had been timed by earlier studies. The split of service from scheduling is on x4,
which the prices were measured on, and was not in the frozen rule. One requested worker is 31% too slow on a borrowed price and decides nothing.

**Incidents:** none
