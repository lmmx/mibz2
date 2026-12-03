# explore--coop-policy-paired

**Question (frozen 2026-12-03, before data):** on the i9, run as cooperative batches paired by global round on Wikidata, does the default decoder, as it builds on this host, beat untuned explicit plans at 4, 10 and 20 threads? Does the comparison survive yielding to other experiments, and a runner restart, with a complete and valid grid?

**What the arms build on this host** (unpinned, the whole machine; `src/parallel.rs` `plan_with`, `unpinned_cell` and `window`):

| threads | `mibz2` (the default) | `mibz2-workers` | `mibz2-coop2` |
|---|---|---|---|
| 4 | lazy `Workers(4)`, 16 slots | `Workers(4)`, 8 slots | `Teams { 2, 2 }`, 4 slots |
| 10 | 8 trimmed lazy workers (`UNPINNED_FROM_TEN`), 32 slots | `Workers(10)`, 20 slots | `Teams { 5, 2 }`, 10 slots |
| 20 | 8 trimmed lazy workers, 32 slots | `Workers(20)`, 40 slots | `Teams { 10, 2 }`, 20 slots |

The default is a worker plan at every cell. The contrast is therefore the default's whole i9 tuning (worker count, kernel and window) against untuned plans with 2 blocks a decoding unit (a worker or a team). It is not a contrast between plans alone, and the ratios are not attributed to any single lever.

**Registration:** `bench/cooperative/bench-coop-policy-paired.json`. It is schema 2 with purpose `comparative-development`, and its contents are:
- 4 batches of 4 global rounds, one warmup each;
- `batch_seconds` 600 and `budget_seconds` 2400;
- an investigation ceiling of 4800 s, which leaves room for one evidence-informed variant;
- a harness built at the dispatched pin by the registered `prepare`;
- the corpus pinned by digest;
- a regime fixed by `measure.regime.equal`.

`roles.candidate` (`c8dd780`) names the decoder source. Dispatch only at a pin where `git diff --quiet c8dd780 <pin> -- src Cargo.toml Cargo.lock` holds. Any change to the plan makes a new experiment.

**Decision rule:** a diagnostic only, with no production change or adoption consequence. `verify_grid` must accept the complete grid before anything is scored. The scoring is the existing paired-ratio machinery (`ab summary`, `bench/coop_decoder.py`): per (arms, threads) cell, the geometric mean of paired ratios with its spread across rounds. The next variant is chosen from the cell with the largest and most consistent gap: either a narrower thread grid around that cell, or more rounds there.

**Role in the migration:** this is the longer real decoder comparison in the cooperative lifecycle's acceptance demonstration (`bench/cooperative/LIFECYCLE.md` §9). It yields to `explore--coop-workers-knee` between batches.

## Record (append-only)
- 2026-12-03: registered and frozen. Not yet run.
- 2026-12-03: question and arm description revised before any data or ready tag, after independent review found the first wording misdescribed what the arms build on the i9 (#2473). The text above is the frozen version.
- 2026-12-03: ready tag set at 2fceb669 and queued (#2476). Not yet run. Next: read back through `evidence:bench-coop-policy-paired@2fceb669` once the workstation has run it.
