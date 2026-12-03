# explore--coop-policy-paired

**Question (frozen 2026-12-03, before data):** on the i9, run as cooperative batches paired by global round on Wikidata, does the default decoder policy (`mibz2`) beat `Plan::Workers` (`mibz2-workers`) and teams of two (`mibz2-coop2`) at 4, 10 and 20 threads? Does the comparison survive yielding to other experiments, and a runner restart, with a complete and valid grid?

**Registration:** `bench/cooperative/bench-coop-policy-paired.json`. It is schema 2 with purpose `comparative-development`, and its contents are:
- 4 batches of 4 global rounds, one warmup each;
- `batch_seconds` 600 and `budget_seconds` 2400;
- an investigation ceiling of 4800 s, which leaves room for one evidence-informed variant;
- a harness built at the dispatched pin by the registered `prepare`;
- the corpus pinned by digest;
- a regime fixed by `measure.regime.equal`.

Any change to the plan makes a new experiment.

**Decision rule:** a diagnostic only, with no production change or adoption consequence. `verify_grid` must accept the complete grid before anything is scored. The scoring is the existing paired-ratio machinery (`ab summary`, `bench/coop_decoder.py`): per (arms, threads) cell, the geometric mean of paired ratios with its spread across rounds. The next variant is chosen from the cell with the largest and most consistent gap: either a narrower thread grid around that cell, or more rounds there.

**Role in the migration:** this is the longer real decoder comparison in the cooperative lifecycle's acceptance demonstration (`bench/cooperative/LIFECYCLE.md` §9). It yields to `explore--coop-workers-knee` between batches.

## Record (append-only)
- 2026-12-03: registered and frozen. Not yet run.
