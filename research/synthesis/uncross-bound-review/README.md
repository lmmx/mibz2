# Independent review of the closed-partition interval bound

Claim: `grothendieckian-synthesis--uncross-bound-review` · Subject: [CR a, *How much rank information can a selective partition omit?*](https://github.com/lmmx/mibz2/blob/0c6693466b9ff62f5bff0a28cda2fbf132776ad4/research/inverse-floor/uncross.md) at `0c6693466b9ff62f5bff0a28cda2fbf132776ad4`, preserved in the [inverse-design validation handoff](https://github.com/lmmx/mibz2/blob/9988f73aa6b4ff7220b451d379e6c2dc492a9440/research/inverse-floor/README.md) at `9988f73aa6b4ff7220b451d379e6c2dc492a9440`.

**Verdict: the bound stands.** In the stated model, any contiguous rank partition of the pinned Wikidata ×1 whose histograms, closure, primary and primitive single lap force the message needs at least **133,554,313 intervals** across 431 blocks. At least **14,115,309** of the 15,147,655 gaps between L runs must be interval boundaries. An independently written checker reproduces every per-block value exactly. The proof's steps check out on a separate reading. An exhaustive search, which decides uniqueness by enumeration and makes no use of the two-swap criterion, found no counterexample in 18.8 million small partitions. The scope limits stated in uncross.md stand as written. The result is a bound on a mathematical partition. It is not a time or memory-access floor, and it says nothing about selection rules, CRC, code positions or computations that observe new information during traversal.

## Frozen question and decision rule

Fixed before the independent run (claim question, 01:49Z): (1) reproduce the committed tables with the original code; (2) recompute the bound from first principles on the pinned input with separately written code; (3) read the proof independently. Any mismatch or proof gap is recorded and resolved before the number is cited. No physical host is involved and nothing is timed.

## 1 · Reproduction with the original code

In a clean worktree at `9988f73a`, with the corpus rebuilt from the `bench-data` windows (`bench/wikidata.py fetch` and `build`, SHA-256 `82f65ace…29915` checked):

- `python3 -B uncross.py | diff -u uncross.txt -` is empty.
- `./uncrosstest.sh` regenerates `uncrosstest.tsv` byte-identically.
- `./payload.sh uncross` regenerates `uncross.tsv` byte-identically in 43 s. Its log reports 431 blocks and 209,700,196 decoded bytes.

## 2 · Independent recomputation on the pin

[indep.rs](indep.rs) is a standalone program. It shares no code with `payload.hpp` or `uncross.hpp`, and was written before either was read. It:

1. parses the bzip2 bitstream itself (Huffman tables, selectors, MTF, RLE2) to recover each block's L column and primary;
2. inverts the BWT, undoes RLE1 and checks every block CRC. The concatenated output equals Python's libbz2 `bz2.decompress` byte for byte (209,700,196 bytes);
3. builds the gap chains from predecessor links rather than the original's forward accumulation along LF. It asserts that the links are injective and that the chains from terminals cover all n−1 gaps, so no gap lies on a cycle;
4. assigns terminal chords to bisection groups with a hash map and solves each group by a per-group Fenwick tree with coordinate compression. Each group gives a weighted longest weakly decreasing subsequence of right endpoints, ordered by left endpoint ascending and then right endpoint descending.

| Column (431 blocks) | Blocks differing from `uncross.tsv` |
|---|---|
| n, ends, longest chain, chains longer than one | 0 |
| all eight `mass`/`count` relaxation columns, lap timed from the primary row | 0 |
| the same eight, lap timed from the row after the primary | 331–361 |

The original times the lap from the primary row (`when[p] = 0`). My first convention started one step later. That rotates every origin by one position and changes individual relaxation values. Every origin gives a valid upper bound, so this affects only the strength of the bound. It does not affect validity:

| Lap convention | Intervals ≥ | Fixed run boundaries ≥ |
|---|---:|---:|
| From primary, four origins (committed) | **133,554,313** (63.6863%) | **14,115,309** |
| From row after primary, four origins | 133,547,309 (63.6829%) | 14,115,322 |
| Both conventions, minimum of eight origins per block | 133,563,184 (63.6905%) | 14,115,609 |

The last row is a legitimate, slightly stronger bound (+8,871 intervals). It shows that the committed number depends on the origin choice at the fourth significant figure. It is not a correction. The committed figure remains a valid statement. [compare.py](compare.py) produces [compare.txt](compare.txt). The per-block tables are [indep-lap1.tsv](indep-lap1.tsv) (identical to the committed table) and [indep-lap0.tsv](indep-lap0.tsv).

## 3 · Independent reading of the proof

Each step, with what was checked:

- **Chains.** For a free gap x with L[x] = L[x+1], stable LF gives LF(x+1) = LF(x)+1, so the arrow x → LF(x) is a gap and is injective. A cycle of arrows would give two distinct ranks with identical infinite left contexts, which is impossible for a primitive word. In-degree and out-degree are both at most one, with no cycles, so the gaps form disjoint paths. Each path ends at a gap with unequal letters. The pin confirms this: coverage is exactly n−1 on every block. ✔
- **Closure propagates freedom.** If x and x+1 lie in one interval with the same letter, closure sends both into one interval, so gap LF(x) is free. Along a chain the free gaps therefore form a suffix ending at the terminal. Free gaps are at most the sum, over free terminals, of their chain lengths. ✔
- **Free terminal chords cannot strictly cross.** Swapping unequal adjacent letters at x, x+1 within one interval keeps every interval histogram. Closure depends only on the histograms, since the LF image of letter a in interval v is a fixed cumulative-count range, so closure survives too. The swap composes LF with the transposition (x x+1): LF′(x) = LF(x+1) and LF′(x+1) = LF(x). This splits the single lap into the two arcs (t(x+1), t(x)] and (t(x), t(x+1)]. A second swap at y, y+1, disjoint because strict crossing needs four distinct endpoints, rejoins them exactly when y and y+1 lie on different arcs, that is, when the chords interleave. The result is a different L with one LF cycle. It is therefore the BWT of a different primitive message with the same numeric primary and the same facts, contradicting uniqueness. Shared endpoints (y = x+1) are correctly excluded. Only this direction is used, so the hard converse of the two-swap theorem is not needed. ✔
- **Bisection relaxation.** The map t ↦ ⌊tP/n⌋ with P = 2^⌈log₂n⌉ ≥ n is injective and monotone. A chord's group is the highest differing bit together with the common prefix, so within a group every left endpoint precedes every right endpoint. Two chords with a₁ ≤ a₂ in a group fail to cross strictly exactly when c₂ ≤ c₁. With ties in a sorted by c descending, a set is pairwise noncrossing exactly when its right endpoints are weakly decreasing in that order. Restricting any noncrossing set to a group stays noncrossing, so the sum of per-group optima is an upper bound. The same holds for each origin, so the minimum over origins is one too. ✔
- **Accounting.** Intervals = n − free gaps, because there are n − 1 linear gaps and the number of intervals is one more than the number of boundaries. Weight one bounds free run boundaries. ✔

Two notes on wording, neither affecting the result:

- uncross.md calls the 209,706,557 ranks "raw positions". They are BWT ranks of the RLE1-encoded block. That is 6,361 more than the 209,700,196 decoded bytes. An outside reader may take "raw" to mean decoded output.
- "Closed gaps" (boundaries) and "closure" (the LF property) use the same root for different things.

The section *Additional scope of the connectivity argument* is not used by the bound, as the note itself says. I did not review it.

## 4 · Exhaustive small-case search

[small.rs](small.rs) enumerates every Lyndon word, i.e. one representative per primitive necklace, and every contiguous rank partition. It keeps the closed partitions. Uniqueness is decided by brute force: every filling of the intervals with the same histograms is enumerated, and those whose LF is a single cycle are counted. For each uniquely specified case it asserts the following:

- no two free terminal chords strictly cross;
- the image of every free equal-letter gap is free;
- free gaps ≤ Σ free-terminal chain lengths ≤ exact maximum-weight noncrossing set (all subsets) ≤ the four-origin relaxation.

| Alphabet, lengths | Necklaces | Partitions | Closed | Unique | Violations |
|---|---:|---:|---:|---:|---:|
| 2, 1–11 | 412 | 260,900 | 23,055 | 10,641 | 0 |
| 3, 1–8 | 1,318 | 128,313 | 44,075 | 19,764 | 0 |
| 2, 1–14 | 2,538 | 13,038,372 | 530,178 | 143,443 | 0 |
| 3, 1–10 | 9,382 | 3,697,977 | 896,235 | 263,472 | 0 |
| 4, 1–8 | 11,464 | 1,219,520 | 550,398 | 192,536 | 0 |
| 5, 1–7 | 14,569 | 808,169 | 474,836 | 183,309 | 0 |

The first two rows are the original range. Their totals (1,730 necklaces, 389,213 partitions, 67,130 closed, 30,405 unique) equal the committed `uncrosstest` summary, which the original code reached by a different route: grouping by supplied facts and applying the two-swap criterion. The remaining rows extend the check to 18.8 million partitions and 782,760 uniquely specified cases. In every closed case where free terminal chords cross, the brute force also finds a second completion. Raw output: [small.txt](small.txt), [small-original-range.txt](small-original-range.txt).

## Reproduce

From the repository root with the pinned corpus at `corpora/wikidata.bz2`, run `research/synthesis/uncross-bound-review/reproduce.sh`. It takes about 100 s on four cores and needs `rustc` and Python 3. It compiles both programs with debug assertions and overflow checks, decodes and checks the pin against libbz2, diffs every committed table, and reruns the comparison. Rebuilding the corpus needs `lbzip2`, which `examples/windows.rs` uses as a second oracle.

## What remains open

This review does not touch the question the handoff names as next: how many independent ordering decisions must be supplied to escape the closed-partition bound. Nor does it touch the two-swap theorem's converse, the gap-order inventory in [gaporder.md](https://github.com/lmmx/mibz2/blob/efeced977374db823bdc0a4fadf150ea7dc0467c/research/inverse-floor/gaporder.md), or any physical cost per interval.
