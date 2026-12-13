claim: decoder-composition--tile-mask-through-worker
by: claude-code
outcome: done
evidence: [record](../../research/composition-probes/tile-mask-through-worker/README.md), [frozen plan](../../research/composition-probes/tile-mask-through-worker/PLAN.md), 1ea3fd0547 (attempt 1 frozen), 38bd104a70 (attempt 2 frozen), Persistent II tile eac80ebf460f, reference b292a2add4cf

Persistent II's fixed-window boundary scanner M carried through a worker on one VM CPU: unchanged M receipts, then an independently written receiver (bzip2 canonical map, not the tile record's tree numbering), then the stock MTF, inverse and CRC stages. Byte-exact ×4 output (single copy `3f075e30…`) and identical symbol content. This independently confirms every M boundary, 41,026 escapes per copy including the 431 ends, and 14,248,328 receipt bytes per copy. Two frozen receivers both lose on whole decode: R/N 1.07431 [1.05666, 1.08948] and gathered S/N 1.07429 [1.05516, 1.08513], +161 ms per ×4. M's own stages reproduce about 100 ms against the stock scanner's 181 ms, but recovery costs 1.5–2.4 ns per word (flatten about 0.9, gathered map about 1.5). That is as much as the stock decoder spends finding and spelling a word. No queue, i9 or adoption.

Utility: 2 | Masks buy a cheaper scanner thread, not cheaper symbols. Any gain needs a scanner-bound pool with receivers on idle workers; the exact paid i9 test is handed off in the record.
