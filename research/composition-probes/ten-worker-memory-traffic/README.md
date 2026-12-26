# `ten-worker-memory-traffic`

What `decode_parallel` moves through memory with ten workers, and one way to move less (A2).

- [PREDICTIONS.md](PREDICTIONS.md): the registered i9 run, `bench-ten-worker-memory-traffic-i9`: questions, grid, predictions, rule.
- [LEDGER.md](LEDGER.md): the byte census and cache simulation that A2 comes from, and the variants that were rejected.
- [a2.patch](a2.patch): A2 against `a60552acc7de`, tests included; the production change has the same `src/`.
- [plan.py](plan.py): the grid. [tm_run.py](tm_run.py) runs it with [tm_probe.rs](tm_probe.rs); [score.py](score.py) judges it.
- [power.py](power.py): why 96 rounds. [machine_code.py](machine_code.py): both arms have the same hot loops.
- [test_score.py](test_score.py): 41 incomplete or altered runs, all refused. [test_run.py](test_run.py): the runner against a stand-in `perf`.

`just validate-bench-ten-worker-memory-traffic-i9` runs the checks. It times nothing.
