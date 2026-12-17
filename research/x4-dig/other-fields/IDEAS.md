# x4-dig, lens 6 of 8: other fields — round 1 idea list

Run 20261217T204856Z-ac351a. Baseline v0.5.33 (`3271d52f`), Wikidata x4 (838,800,784 B), full-buffer
direct whole-output route (`placed::contiguous::budget::attempt_budget`, reached through a staged
research hook because the shipped admission is i9-only). VM: 4 vCPU Xeon (Sapphire Rapids class,
KVM, no SMT), base in-API ~1,600-1,700 core-ms at W=4 (default and JCC-32B both).

Stage shares used for best cases are the x4-core-ms-ledger VM shares (#3604 qbase, same writer as
0.5.33): candidates 2.7, Huffman 10.7, MTF/RLE2 front 8.8, construct first pass ~9, construct
finish ~21, capture 9.1, spelling + tile CRC ~21, page provisioning ~17 (%).

Each idea: source, exact mechanism, the exact cost in this decoder it removes, best case (share of
total in-API core-ms) and why. "dead" = recorded STOP in frontier/dead-ends.tsv for the same
mechanism.

| # | idea (source) | mechanism | cost removed | best case | note |
|---|---|---|---|---:|---|
| 1 | Profile-guided optimisation (compilers: LLVM IR PGO, `-Cprofile-generate/-use`; Chen et al., "AutoFDO", CGO 2016 for the sampled form) | branch weights from a training run drive block layout, hot/cold splitting, inlining, unroll and if-conversion decisions | front-end and misprediction cost of every stage's code layout (the 6.5-8.7% JCC-32B swing in #3630 shows layout alone moves Q by that much) | 5-15% | cross-cutting; trains on off-sample corpora to be honest |
| 2 | Post-link layout (compilers: BOLT, Panchenko et al., CGO 2019) | instrumented binary profile, then function/block reordering, hot-cold split, branch alignment of the final binary | i-cache/iTLB/DSB misses and taken-branch cost; can also align jcc like JCC-32B but by profile | 2-8% | `llvm-bolt-18` is on the VM; instrumentation mode needs no LBR |
| 3 | Huge pages for worker scratch (databases: buffer pools on 2 MiB pages; glibc `hugetlb` tunable) | back the per-worker arenas (edges, OutQ, links, code tape, dictionary) with THP | dTLB misses and (on a guest) 2-D page walks of the random-access construction and chase | 3-8% VM, less i9 | the process-wide tunable is #3478's (i9 registration open); here only as a VM ceiling |
| 4 | Decoupled look-back placement (GPU: Merrill & Garland, "Single-pass parallel prefix scan with decoupled look-back", 2016) | a block whose predecessors' lengths are already published spells during its own walk, skipping the u16 code tape | capture's tape writes and the finish's tape reads (not the chase itself) | 3-6% | needs predecessors done before the walk; at 4 workers mostly not |
| 5 | Wild copy of LONG words (compression: LZ4 / zstd `ZSTD_wildcopy`) | copy LONG dictionary words in 32 B strides that may overshoot into the not-yet-committed suffix, no length dispatch | 6.83M glibc `memcpy` PLT calls (mean 99.8 B) | 1-2% | #3630's own next step; under 10% alone |
| 6 | CRC through the grammar (zlib `crc32_combine`; CRC as a monoid homomorphism over SLP rules) | per-word CRC precomputed in the dictionary, block CRC combined per code by x^(8 len) shifts | the 32 KiB-tile CRC read-back of all output (69 ms of 485 ms finish at W=1) | <=2.5% | per-code combine costs more than it saves for 1-byte literals (81.6% of codes) |
| 7 | Two independent blocks interleaved in one worker's Huffman decode (zstd HUF_decompress4X four streams; bwa-mem2 batched queries) | two dependency chains in flight per core | Huffman decode latency chain in workers | ~4% | dead: two-lane scanner interleave STOP (#81, #96, #108) |
| 8 | Decode straight to the run domain (column stores: decode RLE/dictionary pages to runs, never to values; Abadi et al., SIGMOD 2006) | Huffman table emits RUNA/RUNB run-length increments and MTF ranks into run records directly | the MTF-symbol intermediate between Huffman and front | 3-5% | adjacent to dead multi-symbol tables (#17, #68) and mtf-fold (#2, #58) |
| 9 | Multi-step LF / v-tuples (Kärkkäinen & Puglisi, "Cache friendly Burrows-Wheeler inversion", 2011) | precompute LF^2 with two symbols | dependent loads of the chase | n/a | dead: packed-pair-walk-l3 STOP (#131), labelled doubling STOP (#25) |
| 10 | Balanced move structure (Nishimoto & Tabei, ICALP 2021; Movi, Zakeri et al. 2024) | interval-split balancing for O(1) fast-forward LF in run space | run search per LF | n/a | dead: derived-column move structure FAIL (#113) |
| 11 | Batched page population (`MADV_POPULATE_WRITE`; database pre-faulting) | populate destination ranges in one syscall per slice | per-fault trap overhead | ~0% | arm H in x4-core-ms-ledger already removed 99% of faults with no core-ms change: the cost is zero-fill, not traps |
| 12 | Content-addressed block dedup (genomics read dedup; database result caching) | hash each block's compressed bits; decode each distinct block once, copy the rest | ~3/4 of all decode work on x4 (four identical copies) | ~70% | **rejected on principle**: exploits the benchmark's construction (x4 is a stand-in for 4x the data), zero value on real inputs. Recorded so nobody mistakes it for a lever |
| 13 | Induced bucket pointers for the first pass (suffix sorting: SA-IS, Nong, Zhang & Chan 2009) | fill OutQ from per-byte bucket heads computed once, no per-run queue state | OutQ fill bookkeeping | ~3% | first pass is ~9% in total |
| 14 | `target-cpu` ISA ceiling (compilers) | let LLVM use AVX-512/BMI2 everywhere | scalar code in ALU stages | 2-6% | a CPU-specific build, not admissible as the mechanism; only an oracle |
| 15 | Cycle-leader list ranking for capture (GPU: Helman & JáJá sparse ruling set, 2001) | many short independent sublists instead of 96 chase starts | latency of capture chase | ~2% | out_tail_tour already chases 96 lanes |

Ranking by best case (excluding dead, rejected and inadmissible): 1 PGO (5-15%), 2 BOLT (2-8%),
3 THP scratch (3-8% VM), 4 look-back (3-6%), 8 run-domain decode (3-5%), 13, 5, 6, 15.

Round 1 tests the top three by direct ceiling (they need no oracle: the arm *is* the free answer
for the layout/TLB cost): PGO (in-sample ceiling, then out-of-sample paid), BOLT, THP scratch.
