# Direct-route output residency

Record: [the journal entry](../../../docs/journal/2026-12-23-direct-output-residency.md). Predictions and rules:
[PREDICTIONS.md](PREDICTIONS.md). i9 registration: [i9/README.md](i9/README.md).

| file | what it does |
|---|---|
| `harness/` | one worker of v0.5.35's direct route over one file, for tracing |
| `filter.c`, `sim.c` | Lackey text to line records; ten workers on an i9-shaped cache, with retirement and overlays |
| `region.py` | a worker's lines a block by region, and how many are stored to first |
| `overlay.py` | stages the arms on a scratch copy of v0.5.35 (retirement, arm R, arm O) |
| `ab/` | paired calls, exactness, metadata equality, damaged inputs |
| `arm-r.patch` | arm R as a production change with tests, against `origin/master` 0164e72d; not applied |
| `score.py` | the VM runs' paired ratios |
| `results/` | raw VM rows and the replay's output |

```sh
bash i9/run.sh validate      # builds, corpora, exactness, damaged inputs, scorer; about 100 s
valgrind --tool=lackey --trace-mem=yes --basic-counts=no --log-file=FIFO harness/target/release/output-residency trace W.bz2 BYTES
filter 60000000 < FIFO > W.bin;  sim MODE 2 W.bin:LO:HI ...      # LO:HI from the harness's DST line
```
