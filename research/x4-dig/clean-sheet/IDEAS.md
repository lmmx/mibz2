# Clean-sheet lens: round-1 idea list (written before any measurement)

Lens: design decode pipelines that do not use Open's permutation/interval/link construction
and deferred tour, starting from what the bzip2 format guarantees and which bytes must be
produced. Contract for anything timed: byte-exact against `mibz2::decode`.

Budget (VM, qbase, Wikidata x4, 4 workers, x4-core-ms-ledger): ~1612 in-API core-ms =
1.92 ns per output byte. 10% = ~160 VM core-ms (i9: ~150 of 1513). Stage shares:
candidates 43, huff 173, front 142, construct first 150, construct finish 333, capture 147,
spelling+CRC 338, provisioning 268. Open's inversion end to end (construct + capture +
spelling, excluding CRC/provisioning) is ~0.92-1.15 ns/B on that VM.

What the format guarantees and the output demands: per block, L (n <= 900k bytes after
Huffman/MTF/RLE2), origin pointer, stored block CRC; the decoder must produce the RLE1
expansion of the cyclic LF walk from the origin, check every block CRC and the stream CRC,
and land 838.8 MB in a fresh `Vec<u8>`.

| id | mechanism | cost removed | best case (VM core-ms / % of 1612) | reasoning / likely killer |
|---|---|---|---:|---|
| K1 | Classic T-vector LF walk (counting-sort T, byte-per-step, multi-lane prefetch) | all of Open construct/capture/tape | <0 expected | 3.6 MB T per block, one dependent random load per byte; Open exists because this lost. Measure its rate to price the byte-per-step family. |
| K2 | RLBWT move-structure walk (balanced run-interval table, O(r) entries, L1/L2 resident), byte-per-step, lanes interleaved across blocks | Open construct+capture+tape (~630) and spell translation | up to ~30% if a step costs <=0.4 ns | Each step is load+compare+fast-forward over a small table; killer is instructions per output byte (no word-level skipping). Critical stage: steps/s with K interleaved lanes. |
| K3 | Multi-start split of one block's cycle (lanes start at arbitrary rows, stop at other lanes' starts, concatenate) for MLP in any byte-per-step walk | latency of single-chain walks | enabler for K1/K2 only | Adds a scratch copy (~0.12 ns/B measured in #3630 arm C) because segment offsets are unknown until the end. |
| K4 | Bidirectional macro-scheme (phi/LCP) decode: output as ~2r copies between text positions | per-byte walking | large if positions were free | Needs text positions of run boundaries, which themselves need the walk: circular. Dead by construction unless positions come from a walk over run heads only (= a retained-row tour, i.e. Open's idea). |
| K5 | Forward psi/FL walk fused with RLE1+CRC into the destination (no tape, no length pre-pass) | tape write/read, edited-length pass | ~3-4% | Same family as K2; RLE1 length needs a pre-pass or a staging copy for direct placement. |
| K6 | Identical-compressed-block cache (x4 is four copies of one stream) | 75% of x4 | 75% | EXCLUDED: benchmark artifact (Goodhart); real inputs rarely repeat blocks bit for bit. Recorded so no one mistakes it for a gain. |
| K7 | Zero-fill-free destination: spell each tile into an L1-hot staging buffer and have the kernel install fresh pages from it with `UFFDIO_COPY` (no zeroing, no per-page trap) | kernel zero-fill + fault trap of 205k pages | ~170 (~10%) | Provisioning 268 (17%) minus an in-kernel copy (~0.1 ns/B). Killers: per-page allocation/memcg cost that remains, syscall cost, availability (CONFIG_USERFAULTFD, UFFD_USER_MODE_ONLY). |
| K8 | Trap-free batch provisioning: `MADV_POPULATE_WRITE` of each block's interval by its own worker just before spelling | per-page trap only | ~5% if traps are ~1/3 of provisioning | Zeroing stays; ledger's serial prefault P cost 1.42 us/page (no cheaper than faults), so traps may be small on this guest. |
| K9 | Fused Huffman -> MTF -> run emission in one pass (no symbol buffer) | intermediate symbol write/read | ~3-4% | Reading is 22% total and the symbol buffer is L2-resident; below 10% alone. |
| K10 | Multi-symbol Huffman tables per 50-symbol group (2-3 symbols per probe) | huff branch/probe count | ~5% | huff is 10.7%; even halving it misses 10%. |
| K11 | MTF via run-alphabet / rank cache (skip byte-list moves on index 0/1) | front per-symbol cost | <=8.8% (whole front) | Ceiling below 10% unless combined. |
| K12 | Two-cycle interleaved tour (MLP in the retained-row chase) | capture latency | ~4.5% | Open-structure tweak, outside this lens; ceiling below 10%. |
| K13 | CRC by combination: per-run/per-word precomputed CRC of dictionary words combined with crc32_combine instead of byte CRC | CRC pass | <=2.5% | CRC is already fused per tile. |
| K14 | Direct suffix-array inversion by sorting (radix by rank) instead of chasing | capture chase | <0 | n log n or multi-pass radix costs more than a 1.4 ns chase step. |
| K15 | Kernel-provided output via `vmsplice`/memfd page cache | zero-fill | n/a | EXCLUDED: the result must be an allocator-owned `Vec<u8>`; memfd mappings cannot be freed by `free`. |

Ranking by best case (excluding K6, K15): K2 (~30%), K7 (~10%), K8 (~5%), K10 (~5%),
K5/K9 (~3-4%), K12 (~4.5%), K13 (2.5%), K1/K3/K4/K14 (<=0).

Round-1 tests (cheapest ceilings for the top three):
1. K2: standalone rate of a move-structure walk on the real Wikidata blocks (all 932 x4
   blocks' L columns), interleaved lanes, byte-exact against the block's inverse, vs Open's
   per-byte inversion cost in the same harness. Also K1's rate (plain T walk) as the family
   reference.
2. K7/K8: provisioning ceiling on this VM: fault+zero+write vs MADV_POPULATE_WRITE vs
   UFFDIO_COPY from a hot staging tile, over 838.8 MB, 4 threads; then an oracle in the real
   decoder.

## Added in round 2 (from the K7 failure and the provisioning split)

| id | mechanism | cost removed | best case | reasoning |
|---|---|---|---:|---|
| K16 | THP destination whose huge pages are provisioned exactly once each, in address order, by a shared frontier ahead of the spellers | per-4 KiB fault overhead and duplicate concurrent huge-page zeroing | ~14% (microbench O vs F: 459 vs 705 ms at W=4) | THP alone (H) loses to concurrent first touches of one 2 MiB page; ordered single-owner population removes them. |
