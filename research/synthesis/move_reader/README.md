# Consume the pending move in the worker

12 December · [Plan](PLAN.md) · [One register for rank and width](../directors/README.md) · [Controls](../replication/README.md)

## Contract

The earlier experiment improved isolated production of uniform records. There is no production of uniform records to replace in the original. The stock path widens the decoded symbols and delays run arithmetic to the bitmap MTF front. In the complete scanner, move and width construction can reduce **different** costs depending on the receiving worker.

This trial has a whole-block pool. Each worker starts with a candidate block magic and original compressed bytes, its own parser and retained memory. The test is inside the parallel decoder on [the same archived revision](https://github.com/lmmx/mibz2/tree/12d5507aaeedc349670b2d10fdbaa901b0cfa8a0) as the previous tour check. The public streaming reader has another pipeline. No stock source in the working tree is modified. The [script](build.sh) and [adapter](patch.py) act on a scratch archive. Five separate executables with rustc 1.99.1, opt-level 3, one codegen unit, target-cpu skylake. Builds of the tour print the inherited interface warning.

* open is the original pooled reader. tour uses the previously checked straight segmented writer. fold uses tour with the archive's fused MTF and queue construction (feature mtf-fold).
* wide and slim repeat the folded build with an [early attempt](pool.rs) at each candidate block. On refusal use the original folded path from the same bit, paying both. Try with AVX2 front enabled, 512 to 5,000 selectors inclusive and at most 128 letters. Use the original header, table builder and extended or slow codes. Charge a second [root derivation](words.rs). A hot root entry combines lengths, number of Huffman symbols, number of moves, a delta for the entering word, interior words and the last pending word. Both arms use p=7. Wide carries three moves in 64 bits. Slim caps at two *moves* with three symbols still possible. Each just-started move fits ten bits in a root entry. Use the same real selector changes and end code.
* Emit u32s with the adjusted counter for each move. An initial dummy and one pending item suffice. The low seven bits give the rank. In a separate [MTF pass](front.rs) advance the two live 16-byte registers and any stack tail. Count all widths including the extra number of capped records the original admission bound expects. Rewrite each slot to a letter and width. [From that tape](passage.rs) use the folded caller's actual queue flush, finish wide induction, walk and run the tour writer. No 127 cuts in this tape. An admission failure, bad RLE1 or block CRC also goes to the stock retry. Combined CRC, exact continuation, output and the consumer remain inside the trial. The storage for new roots is 48 or 24 KiB per worker in addition to the original tables. A reserved tape requests four bytes per declared symbol plus 80 bytes, grows on demand and survives between blocks. At the 5,000-selector bound this can exceed 1 MB. No gain in memory is assumed.

A guard ORs attempted counters before any can be discarded. Until the first violation the highest bit is ≤26 so at most fourteen added units shifted by at most 26 fit u32. Refuse if bit 27 or above ever appears. Later wrapping arithmetic cannot erase the refusal. Final positive widths and their sum are tested before induction. The low layout uses safe Rust via existing AVX2 dispatch. This is an x86-64 research build, with no claim of production malformed-input coverage.

## Verification outside the clock

The [two audit builds](audit.sh) with overflow checking compare the entire move and width tape, bit end, original pointer, CRC and end symbol with an ordinary parse of each attempted pinned candidate before MTF. Both [accepted](audit.csv) the same 233 large blocks with 15,141,602 moves, 209,697,662 encoded rows and 209,691,304 final bytes. Both whole outputs match bzip2. The [release check](cert.txt) verifies every one of 838,800,784 delivered bytes including boundaries across 1,724 blocks, no pool fallback, at 1, 3 and 9 workers for all five binaries. The release check alone would allow an inner refusal. [37 generated streams, a concatenation and 225 altered](altered.txt) plus [16 additional generated streams exercising both routes and 224 changes](exercise.txt) all agreed on bytes or error display across the five release binaries. The extra [generator](exercise.py) requires at least one active stream. The audit recorded all 16 active on this run. Every stream in the first set need not exercise the override.

## Measurement

[All timed attempts](time.csv) · [Summary](report.txt) · [Cross](price.py) · [Driver](../diagonal/bench.rs). On the quota-four Xeon VM, affinity restricted to the first four allowed CPUs. Nine workers oversubscribe. Each process gets the ×4 pinned bytes in memory and times one whole decode including the caller's sum. The elapsed time excludes preparation of the input. CPU time is from the enclosing process's child usage and has wider scope. One warmup group then ten balanced groups per worker count. Each arm occurs twice in each position and twice behind every other arm within groups. Fresh processes. No concurrent second trial by this inquiry. Check 838,800,784 and 594502867facfb94 every time. The consumer and dispatch are different from the public reader.

Median ms and **paired** median ratios to fold, with the number below one. Times vary substantially. For example the three-worker wide/fold ratios span .903 to 1.235.

| Workers | open | tour | fold | wide | slim | wide/fold | slim/fold |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 3 | 927.83 | 844.87 | 844.52 | 886.58 | 872.44 | 1.0326 (4) | 1.0573 (4) |
| 1 | 1885.10 | 1865.17 | 1826.16 | 1923.70 | 1946.91 | 1.0284 (2) | 1.0806 (3) |
| 9 | 1515.18 | 1447.51 | 1353.46 | 1524.87 | 1424.70 | 1.1198 (1) | 1.0606 (3) |

All six CPU ratios to fold also exceed one. Both alternatives beat open by paired wall medians at three workers (wide .9216, slim .9363) but so does tour (.9073). No credible incremental gain. I would abandon separate tape production for this particular use. The one-pending-register law could be useful elsewhere if it removes the cost of repairing an unaligned join. The isolated C++ experiment and these complete Rust approaches have several differences. These measurements do not identify any one added cost as the cause, or determine the physical result on the i9. No adoption claim.

## Reproduce

After [fixture recovery](../diagonal/replay.sh) in an absolute data directory and with rustc 1.99.1, run `bash research/synthesis/move_reader/replay.sh "$scratch" "$data"` using another dedicated absolute scratch directory. The five binaries with suffix _sk remain there. For a fresh crossing run `python3 research/synthesis/move_reader/price.py "$scratch" "$data" > "$scratch/new.csv"` then `python3 research/synthesis/move_reader/price.py "$scratch/new.csv"`.
