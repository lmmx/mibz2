# Scanner M carried through a worker

Append-only investigation record, `decoder-composition--tile-mask-through-worker`, 13 December 2026. [Frozen plan](PLAN.md). The freeze commits cited below (pushed 01:56 and 02:01 UTC, each before its timing) are retained unchanged on the branch `research/tile-mask-through-worker-frozen` at `68889843e4b4`. Lab fixtures for the checked full pin only. No queue, i9 or production claim.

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

## Attempt 2 · gathered receiver (frozen in PLAN.md at 38bd104a70, readout fix a5d09c74ea)

This is a distinct rescue. [recover2.hpp](recover2.hpp) flattens each run's word starts and maps eight words per step by AVX2 gathers through a 10-bit peek table. Codes longer than 10 bits take the canonical path: 681,324 words per ×4, about 0.7%. It passed the same correctness gate.

| Contrast | Median paired ratio | 10th–21st order stats | Median difference |
| --- | ---: | --- | ---: |
| **Decode S/N (primary)** | **1.07429** | [1.05516, 1.08513] | +161.1 ms per ×4 |
| Scan s/n | 1.81952 | [1.78561, 1.83174] | +150.0 ms |

[Raw](run2.txt), [readout](run2-stats.txt). S receiver median 237.7 ms. **Frozen verdict: loss.** Per the plan, the timed record stops at two receivers.

## Diagnosis (not a decision; [diag/](diag/))

Rerunning on the same receipts, warm, per ×4:

* The whole receiver again: about 240 ms, the same as cold, so not cache or page effects.
* A popcount pass over all 7.1 M receipts: about 3–6 ms.
* Flattening to word starts, with no symbol mapping: **85–94 ms** (about 0.9 ns per word).
* The gathered map is therefore about 150 ms (about 1.5 ns per word: two dependent 8-lane gathers per eight words).

Both receivers sit near 2.4 ns per word for different reasons, and each stage alone costs about as much as M saves. The stock scanner spends about 1.8 ns per word on everything, including parsing, tables and CRC, by taking one to three symbols per table lookup.

## Independent validation of Persistent II's claims on this host

* **Reproduced.** All deterministic checks of `research/foundations/tile/verify.sh` (digests, `test_clock_tiles.txt`, `clock_tree.txt`) and the recorded readouts.
* **Independently confirmed** with a different receiver and symbol rule: every word boundary and escape of M on ×4 is exact, since the full output is byte-identical with every CRC checked. Exactly **41,026 escapes per copy including the 431 block ends** (164,104 per ×4), 1,781,041 receipts = **14,248,328 bytes per copy**, and receipts per run boundary equal to the 756,468 coalesced runs per ×4.
* **Reproduced on another VM** (4-CPU Xeon @ 2.10 GHz, Rust 1.99.1 from the repository toolchain rather than 1.90.0, GCC 13.3). M's own stages: tree builds about 27–31 ms, walk about 62–65 ms, against the stock scanner at about 181–189 ms. This is consistent with the recorded 0.517 scanner ratio, which compares masks with symbols.

## Conclusion

On one thread, the boundary masks do not make symbols cheaper. Recovering a symbol from known boundaries costs as much as, or more than, the stock table decode that also finds the boundary. The lead is real only for **the thread that runs M**: about 100 ms per ×4 against about 181 ms. The receiver's ~1.5–2.4 ns per word has no serial dependency, so it can run elsewhere. The transfer payload is also smaller than today's: 14.2 MB of receipts plus about 11.9 MB of compressed bits per copy, against about 50 MB of u16 symbol vectors. Masks therefore pay, if at all, only in a pool **limited by the scanner thread**, where receivers run on otherwise idle worker capacity. The masks are best read as cheap synchronisation points. A worker could equally restart the stock multi-symbol decoder at a receipt boundary, without per-word recovery.

**Projection, not evidence.** Serial CPU per ×4 on this VM: inverse and the rest ≈ 2.0 s, stock scan ≈ 0.18 s, M ≈ 0.10 s, receiver ≈ 0.24 s. With W equally effective workers, stock wall ≈ max(0.18, 2.0/W) and candidate ≈ max(0.10, 2.24/W). Equality is at W ≈ 12.4 and the candidate can only win above it; at W ≈ 22 the bound is ≈ 0.56. This ignores scheduling, delivery order and memory traffic, which the Physical Glider results show can dominate.

## Handoff · the next experiment

A paid i9 pool comparison, never assumed from the above. Stock `decode_parallel` against a lab arm where the scanner thread runs M, retains or copies the block's compressed bytes, and sends receipts and code lengths. Workers then run the receiver (or restart the stock decoder at receipts) before the unchanged MTF, inverse and CRC stages. Use ×4 Wikidata at the release-scaling widths, with byte-exact output and every CRC, and the same frozen-interval style as #3152/#3153. Prerequisites: a Rust or safe-SIMD receiver in the lab branch (the C++ FFI here is a fixture), per-thread receiver state (the FFI's statics are single-caller), memory-safety review for any new unsafe code, and an ordinary cooperative recipe registration. If the scanner is not the binding thread at those widths, which #3152's endpoint result makes plausible, the candidate will lose by the added worker CPU, and that should be preserved as the answer.
