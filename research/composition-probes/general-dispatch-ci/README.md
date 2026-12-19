# General dispatch on CI's free runners: run 50122605765

Owner direction, 17 December 2026, and its amendment (`docs/journal/decisions.md`): on CI, run
the general rule at the thread counts the runners' CPUs allow and compare it with the current
route. Workflow `.github/workflows/general-dispatch.yml` on #3635 at `2dffb5ff`, run
[50122605765](https://github.com/lmmx/mibz2/actions/runs/50122605765). Raw records, the
runners' `lscpu`, `ab env` and corpora log are in this directory (`SHA256SUMS`).

**Runners.** Both jobs (ubuntu-22.04, ubuntu-latest) drew an AMD EPYC 7763: 4 CPUs, 2 cores
of 2 SMT siblings. This is a different CPU from the i9-10900K.

**Arms.** One `ab` build. `ARM+general` runs under `with_general_from(1)`, the general rule
at every core count; `ARM+older` runs under `with_general_from(usize::MAX)`, the plan's
decoder and the stream route everywhere. 30 interleaved rounds, a fresh process a run, every
pair's output hashes equal.
- **Whole outputs** at 4 threads on every CPU (the shared affinity of 2 cores): the general
  rule takes the direct contiguous attempt on 2 workers (`decode_parallel`, `mibz2-whole`)
  and the pool on 1 worker (`BzReader::parallel_in_memory`, `mibz2-inmem`).
- **Streaming** at 2 threads one CPU a core and at 4 on every CPU: the general rule changes
  nothing there (no pinned cell below 4 cores, no shared trim below 4). These pairs are a
  null control of the method.

Each cell is general / older wall, the geometric mean of the rounds' ratios with a 95% t
interval (`bench/general_dispatch.py`):

### ubuntu-22.04

| arm | corpus | threads | CPUs | rounds | general / older wall | 95% interval | hashes |
|---|---|---|---|---|---|---|---|
| mibz2 | random | 2 | 0,2 | 30 | 1.0011 | [0.9865, 1.0158] | same |
| mibz2 | random | 4 | all | 30 | 1.0129 | [1.0008, 1.0251] | same |
| mibz2 | text | 2 | 0,2 | 30 | 0.9940 | [0.9705, 1.0180] | same |
| mibz2 | text | 4 | all | 30 | 1.0180 | [1.0061, 1.0299] | same |
| mibz2 | wikidata | 2 | 0,2 | 30 | 1.0103 | [0.9983, 1.0224] | same |
| mibz2 | wikidata | 4 | all | 30 | 1.0044 | [0.9962, 1.0125] | same |
| mibz2-inmem | random | 4 | 0,1,2,3 | 30 | 1.9307 | [1.9200, 1.9414] | same |
| mibz2-inmem | text | 4 | 0,1,2,3 | 30 | 1.6085 | [1.5811, 1.6363] | same |
| mibz2-inmem | wikidata | 4 | 0,1,2,3 | 30 | 2.2950 | [2.2772, 2.3129] | same |
| mibz2-whole | random | 4 | 0,1,2,3 | 30 | 1.1438 | [1.1230, 1.1651] | same |
| mibz2-whole | text | 4 | 0,1,2,3 | 30 | 1.9168 | [1.8968, 1.9370] | same |
| mibz2-whole | wikidata | 4 | 0,1,2,3 | 30 | 1.2064 | [1.1958, 1.2170] | same |

### ubuntu-latest

| arm | corpus | threads | CPUs | rounds | general / older wall | 95% interval | hashes |
|---|---|---|---|---|---|---|---|
| mibz2 | random | 2 | 0,2 | 30 | 0.9933 | [0.9791, 1.0077] | same |
| mibz2 | random | 4 | all | 30 | 1.0118 | [0.9969, 1.0271] | same |
| mibz2 | text | 2 | 0,2 | 30 | 0.9982 | [0.9781, 1.0187] | same |
| mibz2 | text | 4 | all | 30 | 1.0126 | [0.9978, 1.0276] | same |
| mibz2 | wikidata | 2 | 0,2 | 30 | 1.0028 | [0.9972, 1.0084] | same |
| mibz2 | wikidata | 4 | all | 30 | 1.0126 | [1.0052, 1.0201] | same |
| mibz2-inmem | random | 4 | 0,1,2,3 | 30 | 2.0433 | [2.0279, 2.0588] | same |
| mibz2-inmem | text | 4 | 0,1,2,3 | 30 | 1.7318 | [1.7111, 1.7527] | same |
| mibz2-inmem | wikidata | 4 | 0,1,2,3 | 30 | 2.3275 | [2.2901, 2.3656] | same |
| mibz2-whole | random | 4 | 0,1,2,3 | 30 | 1.1996 | [1.1768, 1.2228] | same |
| mibz2-whole | text | 4 | 0,1,2,3 | 30 | 1.9511 | [1.9255, 1.9770] | same |
| mibz2-whole | wikidata | 4 | 0,1,2,3 | 30 | 1.2433 | [1.2371, 1.2495] | same |

## Reading

On two cores the general whole-output rule loses heavily on every corpus:
- `decode_parallel` takes 1.14 to 1.95 times the older stream route's wall;
- the in-memory pool takes 1.61 to 2.33 times.

One worker a physical core halves the workers there, and the stream route keeps all four
CPUs busy. The evidence does not support the whole-output routes at two cores.
`DIRECT_FROM_CORES` stays at 10, the core count where they were measured to win (#3296 and
the 0.5.31 to 0.5.33 release runs). The i9's restricted runs (`bench-general-dispatch-i9`)
decide 4, 6 and 8 cores.

The streaming null pairs, identical code by construction, read 0.993 to 1.018, three of
twelve with an interval excluding 1. That is the method's noise and order floor on these
runners, about 2%. It is the reason the i9 rule's confirmed-loss bound is 1.02.

The runners have no core count where the shared trim or the pinned cells apply (they need
4 cores), so those rules are unmeasured here.
