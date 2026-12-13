# Scanner M carried through a worker

Append-only investigation record, `decoder-composition--tile-mask-through-worker`, 13 December 2026. [Frozen plan](PLAN.md). Lab fixtures for the checked full pin only. No queue, i9 or production claim.

## Attempt 1 · independent receiver, scalar (frozen in PLAN.md at 1ea3fd0547)

**Correctness (untimed, passed before freezing).** Scanner M (`read_tiles<true>`, unchanged) followed by [recover.hpp](recover.hpp) reproduces the stock symbol vector of every block on ×4: 1,724 blocks and 99,917,196 symbols, identical content hash `114ca0e286648df8`. Single-copy output is byte-identical to stock and to SHA-256 `3f075e30…cdaf`, and ×4 is identical, with every block and stream CRC checked by the unchanged decoder. This is an **independent confirmation of M's boundary masks on the whole pin**. The receiver takes word ends only from the receipts, so any misplaced boundary or escape length would have produced a wrong symbol. It maps each word to its symbol with bzip2's canonical assignment (`perm[v + shorter − first]`), not with the tile record's right-numbered tree, complement and open-branch count.

**Receipt format, as derived and used.** Each u64 carries 56 low bits. Bit k marks a word ending after bit `base + k`. A zero top byte means the next receipt's base is `base + 56`. A nonzero top byte carries `escape length + 64·cut`. The escaped word starts at the previous end. The next base is the new end. A cut moves to the next coalesced selector run, and EOB is the escaped word of the last cut. Per ×4 copy: 7,124,164 receipts (57.0 MB) for 99,917,196 words, an average of 14.0 words per receipt.

**Timing** ([raw](run1.txt), [readout](run1-stats.txt), host: 4-CPU Xeon VM @ 2.10 GHz, `taskset -c 2`, 30 pairs):

| Contrast | Median paired ratio | 10th–21st order stats | Median difference |
| --- | ---: | --- | ---: |
| **Decode R/N (primary)** | **1.07431** | [1.05666, 1.08948] | +161.0 ms per ×4 |
| Scan r/n | 1.82974 | [1.80270, 1.85043] | +149.4 ms |

Medians per ×4 for R: Persistent II table builds plus canonical tables 36.0 ms, M walk 64.0 ms, **receiver 240.1 ms**. Stock scanner n: 181.3 ms. Stock decode N: 2,176 ms.

**Frozen verdict: loss.** On this VM, M's own stages (about 92 ms plus parsing) reproduce its roughly 0.5× scanner lead. The scalar receiver then costs about 2.4 ns per word, more than the entire stock scanner, which is itself a serial table decoder delivering 1–3 symbols per lookup. The lead does not survive this receiver. The cause is attributable: the receiver's per-word work (bit-loop trip counts that vary per receipt, a dependent `delta` then `perm` lookup, and range checks) is not cheaper than the stock lookup it was supposed to replace.
