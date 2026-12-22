# What could a different Huffman → MTF/RLE2 handoff delete?

Verdict: **STOP on the bound, no kernel.** The account is
[the journal entry](../../../docs/journal/2026-12-22-huffman-mtf-handoff.md).
[PLAN.md](PLAN.md) holds the arms and the stop rule, committed before timing.
Every timing here is a VM result (4-vCPU Xeon, one pinned core).

| file | what it is |
|---|---|
| `build.sh OUT` | copies the shipped `src/` to `OUT`, adds the probe, builds both layouts |
| `overlay.py`, `probe_block.rs`, `probe_runs.rs` | the probe; the repository's `src/` is not edited |
| `price_i9.py` | puts the VM's saved fractions through `research/cost-map` prices |
| `results/trace-*.txt` | one Open and one non-Open block, buffer by buffer |
| `results/census-*.txt` | lookup and run-token counts for six corpora |
| `results/ceilings-first-run-*` | the run Addendum 1 cites, under its earlier name `ceilings-default-wikidata.txt` |
| `results/ceilings-{default,jcc}-*` | the registered set, 15 rounds |
| `results/replicate-*` | the same arms again plus `N4` (`S4`'s Huffman side alone) |
| `results/column-*` | the column route, 7 rounds |
| `results/i9-pricing.txt` | output of `price_i9.py` |

```
./build.sh OUT
taskset -c 2 OUT/t-default/release/examples/handoff time wikidata.bz2 15
taskset -c 2 OUT/t-default/release/examples/handoff col records.bz2 7
OUT/t-default/release/examples/handoff trace wikidata.bz2     # or census
```

`wikidata.bz2` is the pinned corpus; the others come from `ab gen DIR 16`.

Reading the results:

- `N4` was added after the registered set, to split the saving between the stages for `price_i9.py`.
  It changes no verdict.
- In `ceilings-*-text.txt` the `open` rows are empty (text has no Open block) and print `NaN`.
- The probe's `open` label tests the ratio band and the symbol share, not `OpenCells::cap` in full.
  It matches the shared census on Wikidata and text. In `census-runs.txt` it labels two blocks Open
  that the shared census does not, so don't cite that split.
- `N` and the ceilings compile `if S::STORE` into the shipped loop, a constant that is true for the
  shipped sink. The machine code was not compared with an unmodified build.
