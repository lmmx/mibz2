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
- 2026-12-03: **run and read back.** Attempt `bench-coop-policy-paired/20261203T200108Z-2fceb6690fcb` at 2fceb669: batch 0 archived at 20:02:05Z, the attempt yielded to `bench-coop-workers-knee`, the owner stopped the runner, and a restarted runner resumed the same attempt at 23:23:19Z for batches 1 to 3. Final evidence `dce7adcd` (bundle sha256 `8c0923d7…`, checked), read through `evidence:bench-coop-policy-paired@2fceb669` (continuation `cooperative-rd-lifecycle--read-comparison`). `verify_grid` accepts: 144 cells in registered order, one output hash `a8830caee5c511a6`, regime equal across the restart (powersave/EPP balance_performance, turbo on, no throttling, every batch settled, package 31-34 °C), effort 63.7 s of the 2400 s budget.

  Scored with `bench/coop_decoder.py`'s `geo_ci` on paired walls, 16 rounds a cell (ratio > 1 means the second arm is faster):

  | threads | workers/default | default/coop2 | median wall: default, workers, coop2 | median CPU-s | median RSS MiB |
  |---|---|---|---|---|---|
  | 4 | 1.401 [1.296, 1.514], 15/16 > 1 | 0.456 [0.416, 0.500], 16/16 | 81.0, 118.7, 184.0 ms | 0.36, 0.47, 0.59 | 35, 73, 44 |
  | 10 | 1.178 [1.146, 1.210], 16/16 | 0.336 [0.328, 0.345], 16/16 | 50.3, 58.0, 149.1 ms | 0.40, 0.45, 1.13 | 47, 45, 74 |
  | 20 | 1.123 [1.100, 1.147], 16/16 | 0.190 [0.186, 0.194], 16/16 | 48.4, 55.0, 256.9 ms | 0.40, 0.57, 3.97 | 46, 64, 121 |

  **Reading (diagnostic, no adoption consequence).** The default, as it builds on the i9, beats both untuned plans in every cell. Against `Plan::Workers` the lead is largest at 4 threads, where it also halves peak RSS. There both arms are 4 workers, so the difference is the default's lazy kernel and its 16-slot window. The one round against it (round 15, the default at 144.8 ms against 80 ms elsewhere) is a single outlier, not a trend. The lead narrows to 12-18% at 10 and 20 threads, where the default's trimmed 8 workers do as well as 10 or 20 eager ones on less CPU. Teams of two lose everywhere, and their CPU-seconds grow much faster than their wall: about 10× the default's CPU at 20 threads for 5.3× the wall. At about 210 MB decoded, the default reaches roughly 4.3 GB/s here at 20 threads, unpinned on a short x1 corpus, so this is not comparable to the pinned x4 reference.

  **The evidence-informed variant**, by the frozen rule: the cell with the largest and most consistent gap is default/coop2 at 20 threads (0.190, the tightest interval, every round one sign). Of the rule's two options it takes the narrower thread grid around that cell: `bench/cooperative/bench-coop-policy-smt.json`, the same arms, corpus, arguments and regime at 12, 14, 16 and 18 threads, plus 20 as the anchor. It runs 2 batches of 4 global rounds, with `budget_seconds` 1200. That fits the 4800 s ceiling (63.7 s spent). Its question, frozen before data: across the range where 2 to 10 cores carry both SMT siblings, does the teams' deficit deepen with each added sibling pair, or step at some count? Does the default's lead over `Plan::Workers` hold throughout? Its decision rule is this record's rule, scored the same way. It is a diagnostic with no production consequence, and its dispatch condition is the one above (`c8dd780`).
- 2026-12-03: **variant run and read back.** Attempt `bench-coop-policy-smt/20261203T235610Z-2d6c5edf68e3` at 2d6c5edf (#2478, dispatch condition held). It was taken by the live runner within a minute of the ready tag landing (run-signal finished 23:55:58Z, started 23:56:10Z) and archived 2 batches. Final evidence `127cd407` (bundle sha256 `0b587cf5…`, checked), read through `evidence:bench-coop-policy-smt@2d6c5edf` (continuation `cooperative-rd-lifecycle--read-variant`). `verify_grid` accepts: 120 cells, the same output hash `a8830caee5c511a6`, regime equal, effort 64.0 s. The investigation has spent 127.7 s of its 4800 s.

  | threads | workers/default | default/coop2 | median wall: default, workers, coop2 | coop2 CPU-s |
  |---|---|---|---|---|
  | 12 | 1.137 [1.104, 1.172], 8/8 > 1 | 0.294 [0.278, 0.311] | 49.9, 56.8, 170.6 ms | 1.53 |
  | 14 | 1.047 [0.974, 1.126], mixed | 0.272 [0.254, 0.291] | 52.7, 55.1, 191.6 ms | 2.04 |
  | 16 | 1.102 [1.051, 1.155], 8/8 | 0.235 [0.224, 0.247] | 49.9, 55.4, 213.7 ms | 2.63 |
  | 18 | 1.101 [1.062, 1.143], 8/8 | 0.208 [0.199, 0.218] | 48.5, 54.4, 238.2 ms | 3.33 |
  | 20 | 1.047 [0.973, 1.126], mixed | 0.205 [0.195, 0.216] | 52.8, 55.3, 260.1 ms | 4.03 |

  **Reading against the frozen question.** The teams' deficit deepens steadily with each added sibling pair; it does not step. Each added team of two costs about 11 ms of wall and 0.5 to 0.7 CPU-seconds, from 149 ms at 10 threads (the comparison) to 260 ms at 20. Together with the comparison's 184 ms at 4 threads, the teams' wall is lowest at about one thread per physical core and rises nearly linearly beyond it. The 20-thread anchor reproduces the comparison's cell: 0.205 [0.195, 0.216] against 0.190 [0.186, 0.194], the same sign and size, from a different attempt and pin. The default's lead over `Plan::Workers` holds at 12, 16 and 18 threads (10 to 14%). At 14 and 20 threads, 8 rounds cannot separate it from parity (1.047, with intervals spanning 1). It is therefore smaller than the comparison's 1.123 at 20 threads suggested, and it is not robust at this sample. The run is diagnostic only, with no adoption consequence. The finding is in `findings.tsv`.
