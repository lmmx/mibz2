# Independent validation of the two-swap theorem

Investigation `explore--two-swap-theorem-validation`, 13 December 2026. Subject: Persistent III's [two-swap theorem and shortest determining window](https://github.com/lmmx/mibz2/blob/9988f73aa6b4ff7220b451d379e6c2dc492a9440/research/inverse-floor/gaporder.md) on `research/inverse-floor` at `9988f73aa6b4ff7220b451d379e6c2dc492a9440` (theorem commit `efeced977374db823bdc0a4fadf150ea7dc0467c`). The pause handoff there names this theorem first for proof review, the repeated-type opposite peak in particular. Mathematical and local CPU only. No physical host, queue or spending.

**Verdict: confirmed within the stated scope.** The proof holds step by step. Separately written code agrees with the theorem and the D+2 test on every case tried. That covers every primitive necklace in the exhaustive ranges below, 7,500 random and repetitive words up to length 200, and all 431 blocks of the pinned Wikidata ×1 input. The original pipeline also regenerates its committed tables byte for byte. No step was found wrong or conditional beyond what the original already states. Several surrounding counts were not checked independently; they are listed at the end.

## What was frozen before measuring

The question, in the hold's lease at 01:51:50Z before any code ran, was this. Does the theorem survive an independent reading of the proof, especially the repeated-type opposite peak, and a from-definitions exhaustive checker on small alphabets and lengths? Do the committed Wikidata ×1 thresholds (median 3,665, range 254 to 10,527) reproduce from the pin? The decision rule, stated with that question and applied unchanged:

* Any counterexample to connectivity, to the interval characterization or to k\* = D+2 in an enumerated or random case **refutes** the claim in that case. The case is then recorded, not explained away.
* The pin is **reproduced** only if an independent recomputation agrees on all 431 blocks for `n`, `near_height`, `far_height` and `height`. Any mismatch is recorded and resolved before the median or range is cited.
* Each proof step is marked verified, conditional or gap.

Independence: the checker, the bzip2 block parser and the threshold program were written from the text of gaporder.md and the bzip2 format alone. `gaporder.hpp`, `unamb.hpp`, the test programs and the committed tables were not read before the comparisons below. The tables were then read only to compare against.

## 1. Proof reading

Notation follows the original: column L, sorted column F, stable LF, Ψ = LF⁻¹, height = number of cycles, d = k−1.

| Step | Verdict | Note |
|---|---|---|
| Periodic futures are sorted in any column; equal futures form an interval with a common preceding letter; interval maps are order-preserving bijections; every cycle is primitive and copies sit consecutively in a common order | verified | The preceding letter needs both periods: a sequence with periods ℓ and ℓ′ has period gcd(ℓ, ℓ′), so the letters at ℓ−1 and ℓ′−1 agree. A non-primitive cycle u^m would make Ψ^{\|u\|} the identity on an interval containing a rank it moves. |
| Equal inventories ⇔ same d-prefix intervals with the same letter multisets; shuffling within intervals preserves every rank's first k letters | verified | Induction on prefix length j ≤ d+1. The rows with (j+1)-prefix cu are the LF image of the c's in interval u. Its position and size depend only on letter counts before and inside u. A j-interval is a union of d-intervals, so a shuffle preserves those counts. |
| An adjacent swap of unequal letters transposes two LF images, so it changes the height by ±1. All columns with one inventory are connected by such swaps | verified | Bubble sort inside each interval. |
| Peak, disjoint swaps with different pairs | verified | After a merges A₁∪A₂, b's ranks still lie on different cycles because its pair differs. Both orders give h−1, h−2, h−1. |
| Peak, overlap with three distinct letters | verified | The pairs differ, so the three ranks lie on three cycles. Both braid words aba and bab pass through h−1, h−2, h−1 and meet at the reversed triple. |
| Peak, overlap u v u | verified | LF(i+2) = LF(i)+1 because no u lies between them. If the outer pasts never disagree, the futures are identical, which forces the middle letter to be u. At the first disagreement the new swap's ranks lie on cycle(i) then cycle(i+2) in that order, and these differ. So the swap cannot touch the middle rank, cannot straddle i−1/i or i+2/i+3, and its pair differs from both. |
| Same pair, with some other descent of a different pair | verified | Two applications of the different-pair cases. |
| Same pair everywhere: only two cyclic types remain, one of them repeated | verified | The d-word graph of the single-lap realization is connected. Each window's two d-words lie on one cycle, so cycle types are connected by shared d-words. Adjacent distinct types are followed by LF to a disagreement exactly as before, so descents connect the types. h ≥ 3 with at most two types forces a repeat. |
| Repeated type: a descent uses an extreme copy, always on the same side; a and b cannot overlap | verified | A non-extreme copy's neighbour at the same rotation carries an equal letter. Copy order is common to all rotations, so lower-side use means C_m and upper-side use means C₁. In the single-type case m = h ≥ 3, so C₁ ≠ C_m. Overlap would put the shared cycle on both sides, or make the other cycle both C_m and C₁. |
| **Opposite peak** | **verified** | Q = ab(P) is adjacent to both a(P) and b(P) and has height h. Its descents a and b both join the two halves of A∪B. Let r be the extreme rank of a on the repeated type. Its identical neighbour r∓1 is another copy E: a third cycle, distinct from B because m ≥ 3 in the single-type case and because B has the other type in the two-type case. Neither a nor b touches r∓1, since their ranks lie on A and B. So at Q, E is still its own cycle, still carries the old letter, and shares r's d-interval, while r now carries the different letter. (r∓1, r) is therefore a descent at Q whose pair differs from {A′, B′}. It overlaps a in the u v u pattern (old, new, old), which the proved overlap case handles. Bypassing Q uses only heights ≤ h−1. |
| Induction on the maximum and the number of times it is reached | verified | Heights change by exactly one per swap, so every interior maximum of height ≥ 3 is a strict peak. The endpoints have height 1. |
| First move from a single lap is either a crossing disjoint pair or an oriented overlap triple; k\* = D+2; no pair gives k\* = 1 | verified | A transposition on one cycle splits it into the two arcs between the chord's endpoints. A second disjoint transposition rejoins them exactly when its endpoints lie on different arcs. The overlap orientation was checked exhaustively instead of by hand: see C3 and C4. |
| Final-exit test (unique terminal edge, last-exit arborescence, interval condition) | reproduced, not re-proved | Standard BEST/last-exit reasoning. The interval-condition equivalence was read but not independently reimplemented. The original `unambtest` was rerun and matches its table. |

The scope example 010111010 at d = 3 and the sharpness example (001101, 001011) were both checked from definitions in [examples.py](examples.py). The first has three cycles (0), (0011) and (0111). Its two descents, at lower ranks 2 and 6, both join the two non-constant cycles. No length-9 necklace has its 4-window inventory. The second pair have equal 2- and 3-window inventories, columns 110010 and 101100 at distance 4, and form the entire class.

## 2. Exhaustive small cases · [smallcheck.py](smallcheck.py)

For every primitive necklace and every k from 1 to n+1:

* **C1.** Every member of an ambiguous class has the same (k−1)-intervals and multisets. Where at most 5,000 within-interval arrangements exist, the set of one-cycle arrangements equals the class exactly.
* **C2.** The class is connected by two-swap moves. Each swap exchanges unequal letters with h ≥ k−1, the intermediate column has two cycles, the endpoint has one, and every such move lands inside the class.
* **C3.** Each ambiguous member has another member at column distance ≤ 4.
* **C4.** The brute-force k\* equals D+2 computed two ways: (i) the literal text rule, using crossing chords and the ascending/descending overlap orientation; (ii) the largest weight of any actual two-swap first move.

| Alphabet | Lengths | Necklaces at the largest n | Ambiguous classes at the largest n | Failures |
|---|---|---:|---:|---:|
| 2 | 1–20 | 52,377 | 33,357 | 0 |
| 3 | 1–12 | 44,220 | 17,711 | 0 |
| 4 | 1–9 | 29,120 | 8,952 | 0 |
| 5 | 1–7 | 11,160 | 3,205 | 0 |

The original covered binary to 19, ternary to 11 and quaternary to 9. Ternary 12, quinary and binary 20 are new. Distance 4 is needed at the nearest alternative in every range from binary 6 onwards (for example, 36,294 member visits at binary 19). This agrees with "four is sharp". Full per-length lines are in [smallcheck.log](smallcheck.log).

## 3. Beyond the exhaustive range · [randomcheck.py](randomcheck.py)

A separate exact enumerator works by depth-first search over window counts, stopping at two distinct primitive necklaces. It agrees with exhaustive enumeration on a test word for k = 1..7. For each word it requires exactly one realization at the text rule's D+2 and at least two at D+1.

| Words | Checked | k\* range | Failures |
|---|---:|---|---:|
| uniform binary, n 20–80 | 2,000 | 4–16 | 0 |
| uniform ternary, n 20–80 | 2,000 | 4–11 | 0 |
| uniform quaternary, n 40–120 | 1,000 | 5–9 | 0 |
| repetitive binary, n 30–120 | 1,000 | 5–46 | 0 |
| repetitive ternary, n 30–120 | 1,000 | 4–44 | 0 |
| repetitive quaternary, n 60–200 | 500 | 6–43 | 0 |

No case exceeded the search budget. Histograms are in [randomcheck.log](randomcheck.log).

## 4. The pin, recomputed independently

[bzblocks.c](bzblocks.c) is a minimal bzip2 block parser written from the format: Huffman, MTF, RUNA/RUNB, the last column and origPtr. [thresholds.cpp](thresholds.cpp) inverts each block, checks that it is a single lap, and computes cyclic Kasai LCPs, spot-checked against direct comparison. It then finds `far_height` by binary search on a stack-based crossing test, and `near_height` by exact simulation of the three-rank first-return order under both swap orders. This is a different formulation from the text's orientation rule used in §2.

* The concatenated RLE1 inversions of all 431 blocks equal Python's `bz2.decompress` of the pinned corpus: 209,700,196 bytes, SHA-256 prefix `3f075e30f4f8c734`. Every block is primitive.
* **All 431 blocks agree** with the committed [gaporder.tsv](https://github.com/lmmx/mibz2/blob/9988f73aa6b4ff7220b451d379e6c2dc492a9440/research/inverse-floor/gaporder.tsv) on `n`, `near_height`, `far_height` and `height`. [Output](thresholds.tsv).
* Large blocks (n > 450,000, height > 1): 233. Shortest determining window min 254, median 3,665, max 10,527. Overlap only at best 85, tie 24, crossing pair only 124. All match.

The run took 23 s on four cloud CPUs.

## 5. The original pipeline, rerun

In a separate checkout of `9988f73a`, with the pinned corpus (SHA-256 `82f65ace…9915`), Persistent III's own `unambtest.sh`, `lchange.sh`, `adjacent.sh`, `mountain.sh`, `gaptest.sh`, `unamb.sh` and `payload.sh gaporder` regenerated `unambtest.txt`, `lchange.tsv`, `adjacent.tsv`, `mountain.tsv`, `gaptest.tsv`, `unamb.tsv`, `unamb.log`, `gaporder.tsv` and `gaporder.log`. `git status` was then clean: all nine are byte-identical to the committed files. `python3 -B unamb.py | diff -u unamb.txt -` and `python3 -B gaporder.py | diff -u gaporder.txt -` were empty. GCC 14, local, about 90 s in total.

## Not independently checked

* The 67 two-swap witnesses that preserve every L run boundary, and the 12 that also preserve every MTF-coded width under the real books and selectors. These were reproduced only through the original `payload.sh`. They are not verified legal compressed alternatives, as the original itself says.
* 209,330,655 distinct vertices and 481 vertices with different exit types at the shortest determining length. Also the claim that the first length with all edges distinct still admits another message on 11 large blocks.
* The final-exit interval-condition proof (above).
* Anything about actual legal alternatives (observations.md, separation.md) or about time.

## What this does and does not establish

This establishes that the inventory model's raw-order threshold is a correct mathematical statement, and that the pinned numbers are what the definitions give. The model grants the entire k-window multiset plus the primary. As gaporder.md says, it is a statement about raw order, not about legal compressed alternatives or the cost of acquiring the grant. Nothing here moves the decoder toward or away from 10 GB/s directly. It removes one unverified premise from the inverse-design line. Any design that leans on "≈3.7 kB of exact local context per block forces order" can now cite a checked number.

## Reproduce

From this directory, with `corpora/wikidata.bz2` at the repository root (build it with `python3 bench/wikidata.py build …` from the `bench-data` windows; lbzip2 is needed for that build's cross-check):

    python3 -B smallcheck.py 2:1:20 3:1:12 4:1:9 5:1:7     # about 20 min on four CPUs, mostly binary 19 and 20
    python3 -B examples.py
    python3 -B -c "from randomcheck import main, motif_main
    main(11,2000,2,20,80); main(12,2000,3,20,80); main(13,1000,4,40,120)
    motif_main(21,1000,2,30,120); motif_main(22,1000,3,30,120); motif_main(23,500,4,60,200)"
    gcc -O2 -o /tmp/bzblocks bzblocks.c && /tmp/bzblocks ../../../corpora/wikidata.bz2 /tmp/blocks.bin
    g++ -O2 -std=c++20 -o /tmp/thresholds thresholds.cpp && /tmp/thresholds /tmp/blocks.bin /tmp/raw.out > /tmp/mine.tsv
    cmp /tmp/mine.tsv thresholds.tsv
