# Fresh output is part of the algorithm

How much of the work of making a fresh output can `decode_parallel` pay once instead of several times? Research only: no
production change, no pull request, no i9 run. Target: Wikidata x4, ten workers, i9-10900K, 125.77 ms at 0.5.38, goal 83.88.

**Result, 27 December 2026.** The shared frames ran once on the i9: x4 is 9.4 ms faster (7.5%) and distinct Wikidata 13%, but two small guards lost, so the frozen rule returned #3987, 2.7 ms faster. **What followed:** the pool repaired so that its slab is made only on first demand passed its own i9 run (`FRAMES`, x4 0.927 [0.925, 0.929], -9.04 ms, no guard lost), was merged as #4163 on 29 December and shipped in 0.5.40. See [`i9-frame-pool/`](i9-frame-pool/README.md), which also corrects the price list the paragraph below rests on.

**State before that run.** Without larger pages, everything avoidable, removed perfectly, is worth 10 to 20 ms. What survived checking is one thing: scratch lent
between workers in 2 KiB frames (`frames/`), exact, safe and priced at **1.4 ms (-0.3 to +3.2)**. It has not run on the i9. A frozen proposal is written and waits for the owner. The
compact dictionary built from the eight scratch-materialization branches (`compact-dictionary/`) is exact and safe and worth about 0.4 ms: closed. 2 MiB output pages stay barred
until the owner's conditions are met. All of it together, at its best, misses the goal.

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
| [frames/README.md](frames/README.md) | **the shared 2 KiB frames: invariants, checks, price** |
| [frames/PROPOSAL.md](frames/PROPOSAL.md) | the i9 comparison it needed, frozen. Registered as [`bench-frame-pool-i9`](../frame-pool-i9/REGISTRATION.md), reviewed at `58b4ce5b` and signalled once on 27 December 2026; the result goes in a readback delta |
| [compact-dictionary/README.md](compact-dictionary/README.md) | one dictionary from eight branches, on six bases, and why it closes |
| [i9-4111/README.md](i9-4111/README.md) | what #4111's run did to every price here that rests on counts |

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

Then read "Open" in `ideas/FRONTIER.md`. The owner opened `frames/PROPOSAL.md`: its one i9 attempt is `../frame-pool-i9/`, pinned at `58b4ce5b` (#4139, claim `frame-pool-i9-queue`). Read its receipt under `receipts/bench-frame-pool-i9/` on the `evidence` branch, check the SHA-256, run `score.py` and publish the verdict as it stands. There is no second attempt. Beyond it the campaign is bounded: see `BOUNDS.md`, last section.
