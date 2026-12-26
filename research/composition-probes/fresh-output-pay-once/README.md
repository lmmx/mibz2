# Fresh output is part of the algorithm

How much of the work of making a fresh output can `decode_parallel` pay once instead of several times? Research only: no
production change, no pull request, no i9 run. Target: Wikidata x4, ten workers, i9-10900K, 125.77 ms at 0.5.38, goal 83.88.

**State, 26 December 2026.** Two waves done. Without larger pages, everything avoidable, removed perfectly, is worth 10 to 20 ms; what
survived checking is 0 to 5. 2 MiB output pages are worth -9 to +16, unpriced on the i9 and barred until the owner's conditions are
met. Both together, at their best, miss the goal. One idea was new, cheap and exact enough to build: scratch lent by the stage
(`proto/`). It is being counted.

| read | for |
|---|---|
| [PROTOCOL.md](PROTOCOL.md) | the question, the fixed contract, what belongs to others |
| [LEDGER.md](LEDGER.md) | i9 observations and which of them transfer |
| [BOUNDS.md](BOUNDS.md) | what any mechanism could save |
| [ideas/FRONTIER.md](ideas/FRONTIER.md) | open and closed ideas, with prices |
| [replay/README.md](replay/README.md) | the cache simulation and its limits |
| [PREDICTIONS.md](PREDICTIONS.md), [PREDICTIONS-2.md](PREDICTIONS-2.md) | what #4104's i9 run must show, or the cache prices are withdrawn. Both frozen before it was read |
| [TRAFFIC.md](TRAFFIC.md) | **the i9 run, scored: levels hit, the one difference missed, and why. Read before using any line count** |
| `claim/` | filling dead scratch so that it is not read: built, exact, closed on price |
| `proto/` | the stage pools, as patches on the pinned source, and their counts |

## Pins

Source: `29ce1ebc` (0.5.38 and #4027). Data and evidence digests: `data/replay-inputs.sha256` and `ledger/read_evidence.py`.

## Restart

```sh
git fetch origin claude/loving-goodall-dg1hv3 && git checkout claude/loving-goodall-dg1hv3
python3 frontier/tools/frontier.py brief --rules          # claim: decoder-composition--fresh-output-pay-once
cd research/composition-probes/fresh-output-pay-once
python3 -I ledger/read_evidence.py --fetch EV && python3 -I ledger/read_evidence.py EV > data/i9-observations.json
python3 -I model/price.py data/i9-observations.json; python3 -I model/serial_gap.py EV   # prices, serial time
# traces: build replay/trace, then replay/trace.sh; arms: python3 replay/run.py TRACES ARM[@WORKERS]
# pool: use replay/real (its README section); replay/blocks.py and pool.c read the superseded traces
```

Then read "Open" and "Asked" in `ideas/FRONTIER.md` and take the first item without an answer. Check `origin/evidence` for
`bench-ten-worker-memory-traffic-i9` first (started 26 December, 19:10 UTC) and score both prediction files.
