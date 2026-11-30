# One Segmented walk's hot footprint is its T-vector, about 3.5 MiB, not 6 MiB

In one line: under a simulated last-level cache, one fallback (Segmented) walk at 1 worker stops missing above a 4 MiB LL, on text and on random alike. The walk's effective hot set is the 3.43 MiB T-vector. The segment buffers, `out` and the runs stream through and add almost nothing. `fallback-walk-footprint`'s arithmetic, about 6 MiB a walk so that three walks fill the i9's 20 MiB L3, therefore overstates F by about 1.7x. At about 3.5 MiB, five walks fit in 20 MiB, yet text's onset is at 2.2-2.9 active walks. Pure walk-on-walk capacity does not reach the onset: the rest of the L3 must be taken by the non-walk phases, the scanner and the reader, or the attribution is wrong. That makes question (1)'s PMU cell more important, and it changes the F in question (2)'s cap.

- **Machine:** the usual 4-vCPU Xeon VM (no PMU). valgrind 3.x: DHAT for per-allocation traffic, cachegrind for simulated misses.
- **Build:** master `89c8dc8b`, `cargo build --release --example bzcat`, default features. Each run is `bzcat 1 2` (one worker, two slots), output byte-identical to `bzip2 -dc`.
- **Corpora:** `ab gen DIR 1`. Text is 7,937,675 bytes, 9 blocks (`text.bz2` sha256 `ef63d469…`), and random is 2,000,000 bytes (`69a37c69…`). Text takes the runs fallback (`cells.rs:216` → `runs::fill` → `walk_back_room_with_kernels`). Random takes the column fallback (`cells.rs:191` → `mtf` → the same walk).
- **Files:** `sweep.sh` (the cachegrind grid), `analyse.py`, `llsweep.txt` (raw `cg_annotate` lines).

## 1. What one walk touches (DHAT, text, 9 blocks)

| allocation (site) | peak | read | written | per block |
|---|--:|--:|--:|---|
| `tt`, `runs.rs:1025` (`fill_avx2_trusted`'s `reserve(n + 8)`) | 3.43 MiB, **one** allocation | 25.3 MiB | 58.4 MiB | read ~2.8, written ~6.5 MiB (fill, then the walk's marks) |
| `seg.bufs`, `bwt.rs:1531` (891 reallocations) | 3.26 MiB reserved | 7.8 MiB | 7.8 MiB | ~0.87 MiB each way: one pass over n bytes |
| `out`, `parallel.rs:1398` | 3.18 MiB (in flight) | 68.2 MiB | 27.2 MiB | see the curiosity below |
| `runs.runs`, `runs.rs:707` | 0.81 MiB | 2.8 MiB | 2.8 MiB | |

The 28 November heap census found `tt` reserved twice over (7.03 MiB a worker). That is not reproduced here: across 9 full blocks at 1 worker, `tt` is a single 3.43 MiB allocation. It does not matter to L3, since reserved but untouched pages are never cached.

## 2. The simulated dose-response (cachegrind, D1 32 KiB/8-way, LL swept)

LL misses (read + write) per output byte:

| LL MiB | text: walk | text: program | random: walk | random: program |
|--:|--:|--:|--:|--:|
| 16 | 0.000 | 0.030 | 0.001 | 0.108 |
| 8 | 0.001 | 0.060 | 0.001 | 0.129 |
| 6 | 0.001 | 0.102 | 0.001 | 0.155 |
| 4 | 0.006 | 0.133 | 0.014 | 0.218 |
| 3 | 0.109 | 0.242 | 0.177 | 0.396 |
| 2 | 0.275 | 0.415 | 0.422 | 0.659 |
| 1 | 0.477 | 0.652 | 0.666 | 0.926 |

- **The walk's knee lies between 4 and 3 MiB on both corpora.** That is the T-vector's size, with the segment buffers and `out` behind it as write-streams (the walk's write misses stay about 1-12 thousand at every size).
- **Per output byte, the walk is no more cache-hungry on text than on random.** At 48 KiB of native D1 it makes 1.97 reads, 1.73 writes and 0.82 D1 misses a byte on text, against 2.38, 2.08 and 0.99 on random. So the corpus difference on the i9 is not the walk's own locality. It is consistent with the 28 November explanation that random's slow scanner caps it at 2.3-2.8 active walks.
- **The rest of the program does rise earlier on text,** 0.03 → 0.13 misses a byte between 16 and 4 MiB, from `runs::front_avx2` and the RLE1 and Huffman phases. For co-running workers that are not walking, that is the competing footprint.

## 3. What follows for `fallback-walk-footprint` (held; advisory only)

- **The cap's F:** if (2) is built, F is about 3.5 MiB of `tt` (n × 4 bytes), not 6 MiB. floor(20 / 3.5) = 5 walks, which is above the measured onset. A walk-count cap set from F alone would not bind where the cliff is.
- **For the onset:** at 2.2-2.9 walks × 3.5 MiB = 8-10 MiB, about half the L3 holds the walks. If (1) confirms L3 misses, the competing set is the other workers' non-walk phases plus the scanner, reader and in-flight output. A cap would have to price total resident footprint, not walks alone. If (1) does not confirm them, the alternative causes the claim already lists (DRAM bandwidth, memory-management contention) gain weight.
- **For (1)'s cell:** besides L3-miss stall cycles, record `mem_load_retired.l3_miss` attributed to the walk where possible (the walk's misses should be near zero below about five walks if this model holds).

## Curiosity, not followed

DHAT counts 68.2 MiB of reads of `out` for 7.94 MB of output on text, about 8.6 bytes read per byte, against 1.9 on random. DHAT counts the bytes of every access, so overlapping unaligned vector loads (RLE1's in-place pass, CRC) may inflate this. It has not been attributed to a function.

**Caveats:**
- cachegrind simulates an inclusive two-level LRU cache, one thread and no prefetcher. The i9 has a 256 KiB L2, a non-LRU L3 and hardware prefetch, so the absolute miss rates are not the i9's.
- One worker: it shows one walk's footprint, not the contention among walks.
- Text at scale 1 (9 blocks); its composition moves with the tree (synthesis 45).
