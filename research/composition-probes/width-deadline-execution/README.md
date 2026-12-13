# Width deadlines on four real lanes

**On real threads the width rules save a twentieth of a copy pass. Choosing lanes for them costs five copy passes.** [Frozen question](PLAN.md) at [ef22a032](https://github.com/lmmx/mibz2/commit/ef22a03277). Local four-CPU VM, supplied walk. No i9 or decoder claim.

## What was executed

[Width deadlines](../width-deadlines/README.md) showed that a copy can postpone its date up to a width-derived deadline without deepening its block. In the eight-worker byte model with exclusive written lines, that cut I's earliest-date service from about 42.5M bytes to 26.0M (width remainder A) or 25.0M (v remainder R). Until now, the only timing had been on one worker.

This probe takes [I's line-date constructor](https://github.com/lmmx/mibz2/tree/d5234fd9f044f532ac46c6a9de5d716f69a80e59/research/synthesis/line_dates) unchanged, apart from one [added mode](earliest.patch) for earliest dates. It runs the walk once per arm on all 431 Wikidata blocks. Every arm issues the same 1,962,331 deferred copies of 186,630,309 bytes from identical seeds (asserted). Only dates and lanes differ. The [executor](execute.cpp) is [line rendezvous](../line-rendezvous/README.md)'s four-thread team with schedule S: one block at a time, with a meeting after every nonempty block date.

| Arm | Dates | Lanes | Block dates | Four-lane model bytes |
|---|---|---|---:|---:|
| D | earliest readiness | grouping G | 1,936 | 57,851,211 |
| A | width remainder | G | 2,583 | 47,613,425 |
| R | v remainder | G | 2,583 | 47,120,753 |
| O | online masks | online worker, folded mod 4 | 2,373 | 47,613,984 |
| P | online masks | G | 2,373 | 46,796,010 |

G is the line-ownership pass that the width rules need. Within each date it unites copies that share a line written in that date, either as writer or reader, then places whole components longest first. O is the only rule whose worker comes from the walk itself. O's four-lane bound reproduces line rendezvous's independent S figure of 47,613,984.

An independent validator accepted every plan. It rejected each arm's plan when its dates were collapsed and when lanes were dealt round robin. Every execution matched the decoded corpus outside timing.

## Result

Twelve scored rounds after one warm round, rotating orders ([samples](cost.csv), [score](score.py), [report](results.txt)).

| | D | A | R | O | P |
|---|---:|---:|---:|---:|---:|
| Execution median ms | 29.069 | 26.903 | 26.803 | 26.186 | 26.444 |
| Paired median vs D | | .92449 (12/12) | .94699 (7/12) | .90206 | .90166 (12/12) |
| Walk ms, one thread | 1,912.1 | 1,891.5 | 1,902.4 | 1,966.2 | 1,958.6 |
| Grouping G ms, one thread | 142.7 | 165.8 | 167.3 | 1.2 | 163.5 |

**P1 (R/D) and P2 (A/D) are both UNRESOLVED.** Neither median is below .90. A is faster in every round but saves only 7.6%. Neither rule keeps its saving once charged: compared with D, A's walk and grouping cost +2.4 ms against a 2.2 ms median execution saving, and R's +14.8 ms against 1.5 ms.

The model and the clock disagree. In the four-lane byte model, every arm other than D needs 18–19% less service. On real lanes it saves 5–10%. More dates mean more meetings (2,583 against 1,936), and copy time is not proportional to the largest lane's bytes.

**Line ownership is the cost, not the dates.** G took 143–167 ms on one thread, five to six times the entire four-lane execution of 26–29 ms. O avoids it by choosing its worker while walking. It runs as fast as any width rule (O/R .97965, O/P .96979) and pays about 1 ms for lanes. Its mask dates instead made the walk about 54 ms slower than D's in this run, 30 ms in the check run. Walk and grouping times are one rotated sample per block and arm, not paired rounds, so they are descriptive. Even so, O is the cheapest of the five overall, at about 1,993 ms against 2,084 ms for D or A.

So the width deadlines' modeled parallel advantage does not survive physical execution with its own line-ownership charge. A schedule-level gain has to come from choosing a lane during discovery, as O does, not from better dates followed by a grouping pass. A width rule with an online lane choice and no reader joins would be a different question. It was not tested here.

## Conditions and reproduction

Intel Xeon 2.10 GHz VM, four allowed CPUs 0–3, one OpenMP team, active waiting, GCC 13.3, `-O3 -mavx2 -mbmi2 -mpclmul`. CLOCK_MONOTONIC_RAW from the start barrier to the last meeting. Seeds are restored and deferred bytes poisoned before each execution, outside the clock. Every sample is kept. Excludes entropy decoding, run preparation, CRC and delivery. Process CPU is recorded but [is not a service measure on this VM](../line-rendezvous/README.md#clock-limitation-and-checks).

From the repository root, with both source objects and `corpora/wikidata.bz2` (SHA-256 82f65ace…), run `bash research/composition-probes/width-deadline-execution/run.sh /absolute/new/directory`. That checks only. Add `price` for fresh samples, and `python3 research/composition-probes/width-deadline-execution/score.py research/composition-probes/width-deadline-execution` rescores these.
