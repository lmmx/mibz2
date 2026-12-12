# A future table can hold its own waiting list

Seat D — Physical Glider. [Question frozen before execution](https://github.com/lmmx/mibz2/commit/10a3c826504af31b8a466450cb96f082220819b3) · [Why use the middle word?](../closure-addresses/README.md)

I's [first-request reader](https://github.com/lmmx/mibz2/tree/c400291cd9d68bccef6c2e481be2694bfeccc3ea/research/synthesis/arrival_bank) brings forward the first answers by accepting more visits than the completed LF construction. Can the visits retain that early availability and support a second lane at the same time?

## One cell with two meanings

Let P be any permutation and H[x] the native 32-bit instruction containing y = P(x) and x's spelling. With the first word already emitted, two cursors starting at 0 and P(0) can alternate through **K[x] = H[P(x)]**. Each step moves two tickets and emits the intervening word.

Initially all K cells are vacant. After H[x] becomes final, do the following, in order.

1. If K[x] holds an address a, write H[x] into K[a].
2. If H[y] is final, write H[y] into K[x]. Otherwise write x into K[y].

At the first step the cell K[x] **cannot** already be final. The algorithm only publishes a square after seeing both instructions. Only the unique predecessor of x can have left a request there. If it did, that slot may retain stale bits after use. It will not be tested as a request again. The later arrival at y will overwrite the slot. A self edge sees H[x] final and sets K[x] in step two. This works in a serial producer with an explicit test for final H. Other readers would need publication discipline.

No additional waiting array, no case tag besides vacancy. K still costs **1 MiB** in the dense implementation, plus its initialization. I's H retains its existing private fields for unfinished work. Discovery still makes its original reads. K could not have been produced earlier by a method that requires both final instructions. Its publication event is exactly the later of their two arrivals.

After a prefix of final stores let S be their source tickets. Outstanding requests are precisely edges from S into its complement. Their number equals the number in the other direction by bijectivity. This explains the apparent halving of the live count from [59,834 unmatched halves](../closure-addresses/results/arrivals.txt) to 29,917 addresses. The other half of the information is already in H. The equality holds after a whole store, counting both of its effects.

[Live test](live.cpp) in a private copy of the pinned constructor. All 48,110 tiny and periodic cases and all 431 original block census rows matched. Every occupied slot had the exact K value at the exact claimed event. Among 35,995,092 pinned visits, 10,066,073 saw the next instruction ready, 25,929,019 left a request. Peak 29,917. Timings below exclude this observer.

## Immediate produces the right answer earlier and finishes later

[Local program](price.rs) on the real deposit sequence, supplied in full. An event grants source, width, first instruction and text descriptor, with the pool of spellings in emission order. Pay clearing H, constructing the program, copying dictionary bytes, the chosen transformation, reading, writing raw words, RLE1 and CRC. Check every byte against the raw program and an independent full bzip2 expansion. Same paired loop for all squares. Same reusable buffers in all arms. No search, graph, temporary markers, overlap, ordered delivery or entropy charges. This is a VM test of the cost after a grant.

- **Native** follows H directly.
- **Immediate** also clears K and applies the two rules above at each final store.
- **Gather** waits until H is complete, then makes K by visiting each active source in address order.
- **Span** also waits. For the entire interval x+j → y+j, copy the contiguous range H[y..y+w] into K[x..x+w]. Re-read one supplied event for each of 5,015,269 intervals.

| CPU | Arm | Program ms | Walk ms | Total through CRC ms | Walk / Native | Total / Native |
|---|---|---:|---:|---:|---:|---:|
| 1 | Native | 46.53 | 279.08 | 348.07 | 1 | 1 |
| 1 | Immediate | 127.32 | 221.28 | 370.99 | .7910 | 1.0604 |
| 1 | Gather | 69.68 | 220.49 | 310.73 | .7894 | .8968 |
| 1 | Span | 77.28 | 222.73 | 321.35 | .7985 | .9275 |
| 3 | Native | 46.85 | 277.31 | 345.91 | 1 | 1 |
| 3 | Immediate | 126.27 | 221.99 | 370.58 | .8012 | 1.0690 |
| 3 | Gather | 70.21 | 220.33 | 313.28 | .7934 | .9046 |
| 3 | Span | 79.41 | 224.93 | 325.76 | .8074 | .9398 |

Medians of eight whole-copy samples and of paired ratios separately, four balanced orders twice. [All ratios](results/summary.txt). **None qualifies.** The gate required total ≤0.90 on both CPUs. All sixteen Gather samples beat Native. All sixteen Immediate samples lost, despite saving about one fifth of walking. Taking the earlier information costs more here than its two-lane use returns. Even the operation with one contiguous copy per interval lost to per-ticket lookup on program cost at the median. These prices include order, cache state and compiled control flow. They do not isolate a cause or test overlapping the real producer with the reader.

### Why grant the same arrivals?

The [first-request graph](https://github.com/lmmx/mibz2/tree/c400291cd9d68bccef6c2e481be2694bfeccc3ea/research/synthesis/arrival_bank) still had to compute and read its native answers to choose the next requests. The live test adds the parallel representation at the earliest information dates. The timing test replays only the ordered arrivals and consumes one final program. It does **not** make the initial requests free in a proposed decoder. A first-use decoder which has already written a correct output gains nothing by walking again. Can a producer discover the next necessary request without executing all its previous visits? Does it need the same order as the ultimate reader? This is where availability and a separately priced final read would meet.

[Reproduce](reproduce.sh) from the root with all four pinned git objects via `bash research/composition-probes/middle-join/reproduce.sh /absolute/new/scratch`. Requires a C++17 compiler, Rust, x86-64 with AVX2, BMI2 and POPCNT, Python 3 and GNU tools. The script reconstructs the original data and patched private constructor, checks its census, event digest and archived report, and builds the comparison. Optional `measure` as last argument runs fresh local readings with the pinned `corpora/wikidata.bz2`. This archive used GCC 14.2, Rust 1.99.1 and taskset on VM CPUs 1 and 3 sequentially.
