# Oracle deliveries are bistable at eight workers

A synthesis over the two i9 oracle-crossing bundles of 6–7 December, read cold. Nothing here
re-judges a frozen verdict: both runs are VALID and nothing crosses 83.88 ms. What follows is a
post hoc reading of their rows, offered as a hypothesis for the next registrations.

`verify.py` reads both bundles from `origin/evidence`, checks each SHA-256 against its `.sha256`
file and its receipt, and recomputes `summary.json` (`verify.py --check` compares).

| bundle | SHA-256 |
|---|---|
| `oracle-crossing-2x2/run-20261206T231245Z.tar.gz` | `f670248fd179a1e4bf01146b98b537b39260af3ebf408518dc62df8d0dc7b615` |
| `oracle-crossing-composition/run-20261207T000427Z.tar.gz` | `0595dab4b5997bbac4468234410951dbdcf93c358722caf23640dec0024b16e3` |

## What the rows show

Every arm performs the same fixed piece of work: copying 425 MB of edge scratch (summed over
workers, `replay_edge_copy_ns`). Its time is therefore a per-round probe of how hard the memory
system is being pushed by everything else. Sorting arms by how many supplied deliveries they add to
the control SC (ideal scanning and construction):

| arm | deliveries | wall median (ms) | wall CV | copy median (ms) | largest gap in sorted copy times | low-copy rounds: wall | high-copy rounds: wall |
|---|---:|---:|---:|---:|---:|---|---|
| SC (2x2 / comp.) | 0 | 107.50 / 107.88 | 0.9% / 0.8% | 46.5 / 46.3 | 0.7 / 0.8 | — | — |
| SCa (2x2 / comp.) | 1 | 96.12 / 97.05 | 2.6% / 1.9% | 62.8 / 64.1 | 3.0 / 1.7 | — | — |
| SCb (2x2) | 1 | 104.32 | 1.6% | 47.9 | 1.0 | — | — |
| SCM (2x2 / comp.) | 1 | 89.21 / 88.89 | 4.4% / 1.5% | 47.1 / 48.1 | 1.3 / 2.1 | — | — |
| **SCab** (2x2) | 2 | 102.76 | **12.4%** | 77.5 | **10.7** | 6 rounds, **91.96** | 6 rounds, 117.69 |
| **SCMa** (comp.) | 2 | 113.14 | **10.2%** | 95.8 | **10.0** | 3 rounds, **87.88** | 9 rounds, 115.46 |
| SCMab (comp.) | 3 | 119.30 | 4.9% | 100.7 | 2.7 | (11 of 12 slow; one round at 98.7) | |

- One supplied delivery: unimodal, CV at most 4.4%, copy time within about 3 ms across rounds.
- Two supplied deliveries: **bistable in both runs**. A gap of about 10 ms opens in the copy times,
  and the wall follows it (SCab r(wall, copy) = +0.99; SCMa +0.80).
- Three: almost always in the slow state.
- CPU does not follow. SCMa and SCMab spend 8.21 s of CPU, *less* than SC's 8.57–8.58 s, while
  their walls are 5–11 ms longer. The time is lost waiting, not working.

The composition result delta already reports SCMa's bimodality and the copy-time signature. That
the 2x2's SCab, a day earlier and with different deliveries, shows the same split was not recorded,
and together the two runs order the effect by the number of deliveries.

## What it suggests (hypotheses, not verdicts)

1. **One cause, already on record.** A capacity cliff at eight workers fits this better than DRAM
   bandwidth saturation. The 26 November LLC note
   (`docs/journal/2026-11-26-explore/cold-store-and-rle1-llc.md` §4) found RLE1/CRC cycles jumping
   52% between six and eight workers with no SMT sharing, as the 20 MiB L3 overflows, while
   dead-ends row 8 records that DRAM bandwidth peaked near 15–16.6 GB/s and did not bind. A system
   sitting at a capacity edge is bistable: a small perturbation (for example how a fresh process's
   pages fall across L3 sets) decides which side a round lands on. Each round here is a fresh
   process. Supplied stores push the resident set over the edge one delivery at a time.
2. **The discriminating measurement.** Lead 7 of `decoder-composition` already asks for DRAM bytes
   per decode. These rows say what to look for. A capacity cliff predicts that DRAM bytes per decode
   *jump* between the fast and slow rounds of one arm while GB/s stays well below the ceiling. Bandwidth
   saturation predicts similar bytes in both modes and GB/s near the ceiling. The workstation
   already allows this: the bundles' `host.json` records `perf_event_paranoid = 0` and
   `/usr/bin/perf`.
3. **A free covariate for every oracle registration.** The fixed edge copy is already timed in
   every round. Registering it in advance as an interference covariate, and the largest gap
   in an arm's sorted copy times as a bistability screen, costs nothing and would have shown the
   effect before the verdict was read. A median over a bistable arm describes a mixture.
4. **"M2 gains no support" goes further than the rows.** In their low-copy rounds, codes plus spans
   ran at 91.96 ms against codes alone at 96.12 ms, and ideal MTF/RLE2 plus codes ran at
   87.88 ms against ideal MTF/RLE2 alone at 88.89 ms. These are post hoc subsets of 6 and 3 rounds
   and settle nothing. They do show that the rows cannot separate "the spans information is worth
   nothing" from "a second resident delivery tips the machine over its capacity edge". M2 is a
   paid assembly that *removes* placement traffic rather than adding a store, so the spans oracle's
   loss under delivery contention is weak evidence about it either way.
5. **The interval-cut replication inherits the same risk.** Its handoff is an i9 replication of a
   53 µs-per-block summed-walk saving, delivered as a resident substitute table. In the 2x2 a
   summed-walk saving reached the wall at about 71% (codes: 128 ms summed, 16 ms per worker, 11.4 ms
   wall) and about 20% when a second delivery was added (192 ms, 24 ms per worker, 4.7 ms). That
   replication should record the copy covariate, and its control should keep an equally large
   resident store, so that a lost saving is not mistaken for no saving.

## Limits

Two runs, twelve rounds per arm, one machine. The split point is the largest gap in each arm's
sorted copy times, chosen after seeing the data. No counter data exists for these runs, so the
capacity-cliff reading is a hypothesis that point 2 can test.
