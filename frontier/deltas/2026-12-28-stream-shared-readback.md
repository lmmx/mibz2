claim: decoder-composition--stream-source-pool
by: decoder-composition--stream-source-pool
outcome: partial
evidence: `evidence` branch, stream-shared-i9/run-20261227T232111Z.tar.gz (sha256 2af75aed14a02cbe20fa472fa5e0a8db9e857707f78ca1fe9576dae3852cac96); PR #3923 at 7b1eb37f; review 6524087091

# The whole-block pool on shared cores: ACCEPT and contract PASS, with short text still 0.2 to 0.7 ms slower

`bench-stream-shared-i9` ran once at the reviewed head, 23:21 to 00:51 UTC. The digest matches; the frozen scorer and the contract's judge, rerun offline, agree: cells `ACCEPT` at 8, 10, 12, 16 and 20 threads, contract `VALID PASS`. **#3923 still waits for Louis**: the review asked, before any data, that text wholly above 1.015 at any count go to him, and at 12 threads it is.

**Short text is slower at every count.** The contract's 15.9 MB file, 48 paired rounds on shared cores, over today's reader:

| | 8 threads | 10 | 12 | 16 | 20 |
|---|---|---|---|---|---|
| ratio | 1.019 [1.009, 1.029] | 1.017 [1.005, 1.030] | **1.035 [1.019, 1.052]** | 1.015 [1.004, 1.027] | 1.028 [1.012, 1.045] |
| median, ms | +0.46 [0.14, 0.77] | +0.21 [0.05, 0.48] | +0.52 [0.29, 0.71] | +0.30 [-0.03, 0.66] | +0.71 [0.34, 1.09] |

The repair shrank the loss (0.9 ms in the last contract) and did not remove it. These cells pass only because Wikidata gains at least three times as much. Text eight times as long is level but at 16 threads, 1.019 [1.001, 1.038]. In the contract itself text is level at every count (12, 16, 20 threads: 0.983, 1.008, 0.997).

**The gain**, wall over today's reader on shared cores, 12 rounds:

| input | 8 threads | 10 | 12 | 16 | 20 |
|---|---|---|---|---|---|
| Wikidata x1 | 0.856 [0.813, 0.900] | 0.815 [0.780, 0.852] | 0.820 [0.787, 0.853] | 0.782 [0.752, 0.814] | 0.823 [0.781, 0.867] |
| Wikidata x4 | 0.811 [0.781, 0.842] | 0.783 [0.749, 0.819] | 0.774 [0.742, 0.808] | 0.750 [0.732, 0.768] | 0.774 [0.740, 0.809] |
| 1,200 distinct blocks | 0.808 [0.797, 0.820] | 0.796 [0.777, 0.816] | 0.783 [0.773, 0.793] | 0.795 [0.779, 0.811] | 0.788 [0.779, 0.797] |

In the contract, Wikidata x1 is 0.915 [0.874, 0.958] at 12, 0.941 [0.907, 0.976] at 16 and 0.939 [0.918, 0.961] at 20, and unchanged by design at 1 to 10. This is the streaming reader, not `decode_parallel`.

**What it costs.** On the Wikidata inputs at 10 threads, 24 to 32% more CPU time and 28 to 43% more peak memory (15 to 45 MiB at most).

**A likely cause of what is left.** In the contract `records` is slower at 8 and 10 pinned threads (1.019 [1.010, 1.028], 1.013 [1.005, 1.022]) and `random` at 10 (1.017 [1.008, 1.026]), 0.4 to 0.6 ms, though the pool never runs there. Both 25 December runs lean the same way; nine release preflights do not, which points to this branch. From 8 threads it reads the CPU layout from `/proc` and `/sys` (`Machine::here`) to choose a reader, and the stream decoder's planning then reads much of it again. In fresh processes on a 4-CPU VM that adds 0.27 ms [0.26, 0.27] (600 pairs; a note in `src/parallel.rs` puts a full read at 0.5 to 1 ms), and the i9 has 20 CPUs to list. It fits in size and in starting at 8 threads. It is not shown on the i9, and Wikidata at 8 and 10 pinned is level, which it does not explain.

**Predictions.** Missed: text at 12 (1.035 against at most 1.03), the contract's text at 12 and 20 (0.983 and 0.997 against 1.00 to 1.03) and Wikidata at 16 (0.941 against 0.83 to 0.93), and Wikidata x4 at 16 (0.750 against at least 0.76). Text was forecast at 1.01 and is above it everywhere. The rest are inside.

**The contract's false alarms.** Drawn from the last run's noise with the committed script (`shared-readback/contract_chance.py`), the judge refuses 22 to 24% of builds that keep that run's Wikidata gains and change nothing else (700 draws each): about one in four, where the registration said one in five and the reviewer 26%. A build that changes nothing at all is refused 37% of the time, about two in five, because Wikidata can then read as a loss. This run's noise, with one very noisy cell (text at 2 threads), gives 50% and 59%.

**Not covered:** short inputs that suit the pool (the reviewer's 3.9 MB Wikidata file was 5 ms slower on 4 CPUs, where production never uses the pool); the first block, about 2 ms later there; and a tight thread limit, where the early decoder's `expect` can panic.

incidents: none
