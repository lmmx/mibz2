# Scanner M carried through a worker · frozen plan

Investigation `decoder-composition--tile-mask-through-worker` (claude-code session 18208da77d95), frozen 13 December 2026 before any timing of the arms below. Implements the first validation priority of [the foundations handoff](../../foundations/checkpoint-20261213/README.md#first-validation-priority--carry-a-real-scanner-result-through-the-worker).

## Question

Persistent II's fixed-window scanner M ([tile](../../foundations/tile/README.md), `eac80ebf`) measured 0.517 of the stock scanner N on one VM CPU. M emits boundary masks, while N emits symbols. Does any of that lead survive once a receiver recovers every entropy symbol from the raw bits, the masks and the code lengths, and the unchanged MTF/RLE2, inverse-BWT and CRC stages consume them to full output? Tables, receipt storage, retention and recovery are all charged.

## Contract

* Reference package `b292a2add4cf6718ae054369fb510fead4fc6c84`, which is the pin of the tile experiment. The pinned single copy has SHA-256 `82f65ace…c29915`, made by `research/foundations/checkpoint-20261213/src/corpus.py`. ×4 is held in memory.
* **N**: `clean::decode`, the stock serial decoder (Scanner, Huffman tables, inverse BWT and CRCs).
* **R**: `masks::decode`, the same package with only the block's Huffman stage replaced ([through_build.py](through_build.py)). That stage is the unchanged `read_tiles<true>` from `clock_tiles.hpp`, then the [independent receiver](recover.hpp), which writes the identical `syms` vector including EOB. Persistent II's tree builds and the canonical tables are both built anew for every block and charged. Receipts go to a reused 7.2 MB buffer and are consumed per block on the same thread. Every later stage is stock.
* **n / r**: the stock Scanner and the candidate Scanner, delivering identical symbol vectors (secondary).
* Correctness gate, untimed ([driver](through_driver.rs) `verify`): full symbol content identical on ×4 (1,724 blocks, 99,917,196 symbols), single-copy output identical to N and to SHA-256 `3f075e30…cdaf`, ×4 output identical. **Passed before this plan was frozen.** Every timed R and N round also checks all CRCs and the output length.

## Measurement and decision rule

This Linux VM has 4 CPUs (AVX2, BMI2). One binary, `taskset -c 2`, order `NRnr` (warm, discarded) followed by `NRRNnrrn` ×15. That gives 30 pairs per contrast, pairing the k-th R with the k-th N. [stats.py](stats.py) is the readout.

**Primary:** the median paired wall ratio R/N for whole decode, with the 10th/21st order statistics of the 30 ratios as a distribution-free interval (about 95.7%).

* Upper < 1.000: the scanner lead is retained, in part, through the full serial decoder on this VM.
* Lower > 1.000: loss. The receiver costs more than M saves.
* Otherwise unresolved.

The scan-only r/n is descriptive. No exclusions, retries or other deciding statistics. One sample. A rebuild sample may be reported as descriptive only. Budget is under 10 CPU-minutes of timing. No queue, i9 or workstation spend. The result does not address parallel transfer to another thread, malformed input, partial buffers or production.

## Attempt 2 · frozen before its timing (after attempt 1's recorded loss)

This is a distinct rescue, not a retry. Attempt 1's receiver spent about 2.4 ns per word, using per-receipt variable bit loops followed by a dependent length-indexed canonical map. [recover2.hpp](recover2.hpp) instead uses the independence the masks provide. Each selector run's word starts are flattened to an array, with eight unconditional stores per round. Words are then mapped eight at a time by AVX2 gathers: a 4-byte gather at the start, a byte reversal, a variable shift, and a gather through a 10-bit peek table built from the canonical code. Codes longer than 10 bits are flagged and mapped by attempt 1's canonical rule. Peek tables are rebuilt per block and charged. M, the receipts and every later stage are unchanged.

* Correctness gate, untimed: identical ×4 symbol content `114ca0e286648df8`. Single-copy and ×4 output are identical to N and to `3f075e30…cdaf`. Attempt 1's receiver also still passes in the same binary. **Passed before this freeze.**
* Same host, CPU and binary type. Order `NSns` (warm, discarded) followed by `NSSNnssn` ×15, giving 30 pairs. The readout is `stats.py --arms SNsn`.
* **Primary:** median paired S/N whole-decode wall ratio with the 10th/21st order statistics. Upper < 1.000 means retained, lower > 1.000 means loss, otherwise unresolved. s/n is descriptive. One sample, no exclusions or retries. If this also loses, the record stops at two receivers; a third requires a new distinct justification. Budget is under 10 CPU-minutes. No queue spend.
