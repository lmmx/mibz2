# `ten-worker-memory-traffic`

Investigation `decoder-composition--ten-worker-memory-traffic` (base `0.5.38` at `a60552acc7deef25c68515f50932acc87cb3634f`).
Research only: no production `src/` change, no queue row appended, no i9 signal sent.

## Files

- [LEDGER.md](LEDGER.md): exact byte census, Cachegrind/Callgrind simulation (`256 KiB` L2, `2 MiB` L3-share,
  `16 MiB` L3), reconciliation with the `0.5.35` i9 `3.457 GB` total, unexplained residuals, and ranked
  avoidable-traffic table covering all 12 tested variants.
- [PREDICTIONS.md](PREDICTIONS.md): frozen question, contract, predictions, and decision rule for the i9
  comparison (`base` vs `A2`), measuring wall time, `getrusage`, core PMU, and `uncore_imc` DRAM traffic
  together (plus diagnostic `base` at `W=8` vs `W=10`).
- [a2.patch](a2.patch): 14-line safe-Rust patch (`Program::tape` separate from `Buffer::pre`, plus
  copying small `mtf_compact` outputs `n <= 64 KiB` into `buf.pre`). SHA-256:
  `eddcc0c659273a05fa8bf698bc0cbc49e7b45604f8738ab1b9f225d6dd31a69f`.
- [tm_probe.rs](tm_probe.rs), [tm_run.py](tm_run.py), [score.py](score.py), [run.sh](run.sh): self-contained
  runner and frozen scorer. Validate locally with:
  ```bash
  bash research/composition-probes/ten-worker-memory-traffic/run.sh validate
  ```
- `data/`: raw census JSONs and Cachegrind TSVs.
