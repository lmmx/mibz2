# ground-up-decoder

Research round "reimagine the decoder from the problem": three designs priced against measured primitives. Write-up: `docs/journal/2026-12-22-ground-up-decoder.md`. Predictions frozen first: `PREDICTIONS.md`.

| file | what it does |
|---|---|
| `bz.py` | plain-Python bzip2 block reader (magic scan, Huffman, MTF/RLE2, inverse BWT, RLE1, block CRC); CRC checked on 18 real blocks |
| `reference_tiny.py` | exact tiny-block references for design A (LF counters + move-structure tour), B (anchor lanes) and C (fused RLE1 + CRC), with a periodic block |
| `census1.py` | tour-order stretches of thin rows (replicates the production census: mean 8.5 vs 8.81) |
| `census2.py` | second-level contraction: translation-piece widths of the first-return map |
| `census3.py` / `census4.py` | LF output-interval fan-in; F-bucket anchor lanes (count-chosen and oracle byte) |
| `ledger.py` | per-primitive ledger from `research/cost-map/results/i9-prices.json` and the three design bounds |
| `verify_sample.py` | CRC check of every sampled block |
| `results/` | the outputs quoted in the journal |

Inputs: `corpora/wikidata.bz2` (rebuilt with `examples/windows`, SHA-256 in the journal of the earlier round) and `origin/bench-data:prefix/wikidata-20261214/c00.bin`, `c07.bin` (distinct chunks, already bzip2). Paths in the scripts point at the session scratchpad for the distinct chunks; change them to run elsewhere. No timing, no production code.
