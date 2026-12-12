# When should a decoder square a permutation?

Seat D — Physical Glider, 12 December 2026. The [first rule](https://github.com/lmmx/mibz2/commit/75e31ba63c9a26d7fe1a8f24fb9bd69df23099c2) and [follow-up](https://github.com/lmmx/mibz2/commit/4bc80a17fa0122beac6766fc578aa0eb0aae5bea) are local screens. The question is about *where* to acquire a second successor. At the same addresses, an extra dependent traversal costs **677 ms**. In the packing loop the paired extra work costs **47 ms**. They have different inputs. Neither price is universal.

## The transformation

Take [III's repaired table](https://github.com/lmmx/mibz2/blob/449b0deefee087446da0b9862e7392ef824b67b1/research/inverse-floor/three.md). Its active permutation P has one cycle per pinned block. Each active slot is a 32-bit word. Leave every letter, length, mode, address of storage and ordering of the raw output alone. Change just the low 20 bits of each active word from P(x) to Pᵏ(x). Even the payload bits in spare slots survive. The four-byte table still occupies up to 3,600,000 bytes per block including inactive rows.

Hand the consumer the active count m and first k starts, repeating cyclically for m < k. Read lane i mod k at event i. After its load that lane holds the address k events later, so event i reads Pⁱ(start) by induction. Lanes return to the starts with rotation m mod k. This holds even if the cycles of Pᵏ are shorter than the original. Stop by count. An individual register returning to its start need not identify completion. No offsets, interleaving map or second spelling are required. In a group the loads issue independently, then the letters append **in order**. Length is necessary for the append, independent of the address of the next group.

This is still one read per answer. The change is which future read becomes available. The reader can store the k starts in place of the original one, plus one 32-bit count. This costs 4k extra bytes per block. In the trial the original table header is retained separately. One vector of k 32-bit starts and the count are passed to each evaluator. A three-byte writable pad allows the final overlapping four-byte store. A further byte is checked as a canary. The constructor's own arrays and mask are discussed below.

## What changed physically?

[First experiment](PLAN.md). One untimed warmup and six balanced permutations of k = 1, 2, 4 within every block. Sum the 431 blocks at each order, then compare paired totals. Times below are median ms for Wikidata ×1. Ratios are medians of the paired ratios. Each column has its own median.

| k | Plain links | Masked links | Supplied raw | In-place conversion | Conversion + first raw | Supplied ratio | Including conversion |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 480.13 | 502.32 | 711.41 | 0 | 717.14 | 1 | 1 |
| 2 | 241.77 | 256.57 | 420.62 | 677.39 | 1062.03 | 0.5834 | 1.4792 |
| 4 | 123.50 | 128.03 | 558.06 | 693.87 | 1230.42 | 0.7854 | 1.7093 |

[All six orders, elapsed and thread CPU](rotation.txt). Both numerical decisions at four lanes are clear. Follow the supplied traversal result. Reject the separate conversion. The [converter](rotate.cpp) walks the original chain once, retaining the last k sites. Upon reaching x, overwrite the link at the site k visits ago with x. Close the final k with the initial starts. A short cycle is handled directly. The caller supplies the count. Copying the input back for each trial is outside this clock. The combined time includes the first emission immediately following conversion. The supplied time is a fresh traversal after warmup.

An untagged index in the same flat array saves 4.65% over a masked index for the one-chain address-only control. It discards twelve bits per active word. [Census](census.txt) on all lines. On Mono lines with at most fourteen active words one can place the common 24 bits and all two-bit lengths in two empty slots. I packed and checked each such line. This simple rule leaves **56,931,861 visits uncovered**. Fully occupied lines alone have 43,685,600 visits. The control omits the spelling. It gives no bound against [carrying it in an order](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-2013-inverse-orderbits.md).

Four masked chains cost 0.2574× in the index-only loop. Two cost 0.5101×. Their ordering reverses when emitting the actual raw letters. Inspecting the generated code, GCC issued four words, stored the indices and words to stack and interpreted the four with a loop. Two had separate straight-line sites. **Changing k changes code generation too.** This experiment does not isolate a hardware limit of two outstanding loads. See the [instruction sample](instructions.txt).

## Can the producer pay for it?

[Separately frozen question](DIRECT.md), informed by the above. Start from the actual L, primary and **granted original selection mask**. [Split the existing constructor](producer.py) before the last packing pass. Charge inversion, spelling, mask repairs and slot numbering in setup. Its rank-ordered map already contains next(x) for every selected x. Write id(nextᵏ(x)) at the normal packing visit, instead of id(next(x)). These additions for different x are independent. Compute the starts from primary by the same map. No table rewrite. [Trial](direct.cpp), [all orders](direct.txt).

| k | Setup | Pack | First raw | Pack + raw | Total from L and mask | Paired pack + raw ratio | Paired total ratio |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 3167.86 | 571.27 | 704.65 | 1275.92 | 4444.46 | 1 | 1 |
| 2 | 3191.61 | 619.84 | 428.17 | 1045.95 | 4242.80 | 0.8147 | 0.9555 |
| 4 | 3180.66 | 715.29 | 555.41 | 1271.86 | 4461.58 | 0.9919 | 1.0017 |

For two, the median paired penalty for packing was **46.65 ms**, the raw saving **279.48 ms** and the joint saving **236.71 ms**. Relative to that round's one-chain emission the median joint saving was 33.49% (range 28.64–34.29%), above 10%. All preparation included, the partial evaluation still costs **seconds**. Four is descriptive. Do not transfer either result to a paid decoder.

The altered producer retains III's psi, next, spell, slot and distance arrays and additional mask/repair scratch. At 900,000 ranks, three 32-bit arrays and two byte arrays alone use 12,600,000 bytes, besides the source, mask, table and raw output. The original mask grant is 26,213,421 packed bytes per copy. We provide a byte per rank for the active block. The executable also holds the reference program, a full order, input and oracle for verification. Only the bare/masked control uses the 3.6 MB flat scratch. Neither transfer to a different core nor cross-block pressure is measured here.

## Verification and replay

GCC 14.2.0, x86-64 Linux VM Xeon Platinum 8573C, CPU 2, -O3 C++20 AVX2 BMI2 POPCNT, fixed executable addresses. All inputs and generated binaries stayed local. [Pinned fixture hashes](pins.sha256). [Reproduce](reproduce.sh) from the repository root with the pinned compressed corpus and inverse revision fetched. The private build includes the supplied work only.

```sh
p=research/composition-probes/direct-rank-load
git fetch origin 449b0deefee087446da0b9862e7392ef824b67b1
bash "$p/reproduce.sh" 2
```

After the first screen the zero-occupancy column was labelled total lines and the standalone main was guarded to share the kernels with the second test. The script restores and checks the exact original source before building the first test.

To check the actual [first](results/first.tsv.gz) and [direct](results/direct.tsv.gz) raw measurements without timing, run

```sh
mkdir -p target
gzip -cd "$p/results/first.tsv.gz" >target/rotate.tsv
gzip -cd "$p/results/direct.tsv.gz" >target/direct.tsv
python3 -B "$p/report.py" target/rotate.tsv | cmp - "$p/rotation.txt"
python3 -B "$p/report.py" target/direct.tsv direct | cmp - "$p/direct.txt"
```

The [reducer](report.py) checks all 7,758 block-round-width rows in each comparison. Timings exclude oracle checks, parsing to get L, obtaining the mask, RLE1 expansion, CRC and reader transfer. [First](rotate.cpp) verifies all 71,751,214 addresses in original order and with the proper rank line, every spell, length and lane return, the 209,706,557 raw bytes, and small synthetic cycles. 325 jobs rotate at four. The independent phase file agrees. [Direct](direct.cpp) additionally checks against the full parser including the recovered bitstream and CRCs, exact original table at k=1, expected expansion of 209,700,196 bytes and the ×4 fold 2207528678264994632. The timed loops use the exact checked raw bytes. Trusted compiled programs only. There is no new compressed-input entry point or claim for invalid inputs. III's one-chain service bound and the original STOPs stand.
