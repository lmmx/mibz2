# Why a mid-block Huffman lane cannot find its table: a likelihood argument, measured

Investigation `explore--knuth-phase-evidence-bound`, 4 December 2026. Offline exact counting on
`corpora/wikidata.bz2` (SHA-256 `82f65ace…`, 431 blocks, 24,979,299 symbols); no timing, no
production change. Registration frozen before measurement: [registration.md](registration.md)
(commit `0964ff66`). Mathematical material: the read-only `spin-arb/knuth-fascicles` inventory at
`ad101d65`.

## Verdict

**CONFIRMS the statistical half of the 2026-11-27 STOP, now with a mechanism and a bound.**
A speculative Huffman lane started at a true codeword boundary in the middle of a bzip2 block,
but not knowing its symbol index mod 50, cannot reliably recover that phase from the bits. This
holds even when it scores hypotheses with the block's *exact* symbol frequencies. Under the
frozen rule the maximum-likelihood order-0 test picks the true phase strictly best in
**34.1%** of 1,352 evaluated starts after 5,000 symbols (rule: < 50% ⇒ CONFIRMS), and in
**25.1%** after 2,000 symbols (REFUTES needed ≥ 95%).

The [2026-11-27 note](../../../docs/journal/2026-11-27-explore/huffman-self-sync.md) measured a
merge-only estimator and left the mechanism of the slow collapse untested. The mechanism is the
following short theorem plus two measured constants.

## The theorem: complete prefix codes carry no evidence about which code you are reading

1. **Every table bzip2 actually uses here is a complete prefix code.** All 1,606 tables that
   some selector references have Kraft sum exactly 1. The other 190 tables are lbzip2's
   unreferenced fillers (every length 20, Kraft sum `alpha * 2^-20`), which no selector can
   reach. So no codeword is ever invalid. Under every one of the 51 (or 801) wrong hypotheses
   the experiment saw **0 invalid-codeword contradictions in 1.71 G decoded steps**.
2. **A complete code's implied model gives every parse the same likelihood.** If a table's
   implied model is `Q(s) = 2^-len(s)`, a parse of `N` bits into codewords `c_1..c_k` has
   probability `prod 2^-|c_i| = 2^-N`. This is the same for every complete table and every
   phase. Bits alone, scored by the codes themselves, never favour the true schedule.
3. **So every piece of evidence must come from outside the code**, from how far the block's
   true symbol law `P` departs from `Q`. Per symbol, a correct hypothesis scores
   `E_P[log2 P + len] = D(P||Q)`, and a wrong one about `-D(Q'||P')`. On Wikidata
   **`D(P||Q)` is 0.0314 bits a symbol**: mean code length 3.7485 bits against an order-0
   per-table entropy of 3.7172 bits. bzip2's Huffman tables are within 0.84% of the order-0
   entropy, which is exactly what makes them useless as a phase detector.
4. **Evidence accrues only where the hypotheses disagree.** Hypotheses `d` and `0` read the
   same table wherever `sels[g(i)] = sels[g(i+d)]`. 62.4% of selectors repeat the previous one
   (surface row `S`), and Huffman self-synchronisation re-merges diverged paths within a few
   codewords. Wrong-hypothesis paths are byte-for-byte on the true path (same bit position and
   symbol) for 7.7% of their steps at `|d| <= 25` and 3.3% at `|d| <= 400`. Their scores differ
   only on the rest.
5. **The only hard contradiction is a premature end-of-block**, 1,948 of 342 M wrong steps
   (`5.7e-6` a step, about `2^-17.4`). That is too rare to matter within a block.

The best of 50 wrong hypotheses outscores the truth on average. The mean margin of `d = 0` over
the best wrong `d` stays negative through 5,000 symbols (−1.65 bits). Selecting a maximum over
many near-equal random walks rewards luck, and the truth's drift (0.03 bits a symbol, earned
only on the disagreeing fraction) is too small to win in time.

## Measurements

`data/m1-m4-frozen-diag.txt` (frozen configuration: every 4th block, 32 starts at true
boundaries, seed 20261204, `d` in −25..25, up to 5,000 symbols, oracle models with +0.5
smoothing). `data/sens-801-hyp.txt` is the sensitivity row at `d` in −400..400, 8 starts a
block, matching the 2026-11-27 hypothesis count.

| symbols after start | order-0 oracle, 51 hyp: d=0 strictly best | weakly best | order-1 oracle, 51 hyp | order-0, 801 hyp | order-1, 801 hyp |
|---:|---:|---:|---:|---:|---:|
| 50 | 2.2% | 51.5% | 6.2% | 0.6% | 2.5% |
| 200 | 5.3% | 30.9% | 20.9% | 2.0% | 17.3% |
| 1,000 | 17.2% | 22.0% | 52.9% | 14.5% | 52.4% |
| 2,000 | 25.1% | 26.1% | 66.7% | 24.6% | 67.6% |
| 5,000 | 34.1% | 34.1% | 71.6% | 36.5% | 70.4% |

"Weakly best" counts ties. Early on these are hypotheses that have decoded *identically* to the
truth so far, which is no evidence at all. A mean block holds about 58,000 symbols, so 5,000 is
8.6% of a block.

The order-1 row is an oracle *sensitivity*, not a practical estimator. It conditions each
symbol on its predecessor using the block's exact bigram counts per table, information a lane
cannot have before decoding. Even so, 28–30% of starts remain unresolved after 5,000 symbols.
Sequential structure does carry far more evidence than order-0 frequencies. The ceiling it
implies is still well short of what a speculative scanner needs, and a learned or estimated
model can only do worse than the exact one.

**Scope.** Start bit positions are true boundaries. Bit-level sync is already cheap (2026-11-27
experiment A), so only the symbol-index phase is hypothesised. The result is about the
statistical half of the STOP. The dominance half (the magic-candidate scan already parallelises
across blocks with exact start states, and pooled scanning only moves CPU onto binding workers)
is untouched and remains sufficient by itself. One corpus: Wikidata as written by lbzip2.
Reference-bzip2 tables are also complete (Huffman trees are full), so the theorem transfers;
the constants do not.

## Second result: CRC-32 over RLE1 runs by polynomial jumps is a null on Wikidata

The operative Knuth material on CRCs (pf1a §7.1.3, eqs. (179)–(183): the CRC as a remainder in
GF(2)[x], computed bytewise or eight bytes at a time with two MXOR matrix products) suggests a
composition the decoder does not use. The CRC of a run of `m` copies of byte `b` is
`crc·x^(8m) + clmul(b, S_m) mod p` with `S_m = sum x^(8j)`, so an RLE1 run could be checksummed
in two carry-less products instead of `m` bytes. Its whole value is bounded by the share of
output that lies in run extensions. `rle1_run_census.py` counts it exactly:
**5,668 of 209,700,196 decoded bytes (2.7e-5)** are RLE1 run-extension bytes, and none lie in
runs of 64 or more (`data/rle1-run-census.txt`). The surface row `R` agrees (89.4% of runs carry
no extra bytes). Null: no CRC work to skip on the primary workload. It could matter only on
run-heavy guards, where the shipped `memset` and PCLMULQDQ fold are already cheap.

## How operative the Knuth inventory is for this decoder (pinned `ad101d65`)

**Relation to the census in #2492** (`research/explorations/knuth-fascicle-operativity/`,
merged while this record was in review). That independent census of all 350 concepts reaches
the same scope deficiency (its D1), the same absence of interval exchanges (D4) and of
carry-less CRC (D5). It also kills the table-free sideways-addition code-length probe. Read
that census for the full concept-by-concept map. This record adds two things the census does
not have. First, a source-coding deficiency (Kraft equality, implied-model likelihood) that
blocked a concrete theorem until it was derived independently. Second, the exact null for the
`x^(8m) mod p` RLE1-run composition, which is the operative pf1a CRC material carried one step
further. The table below is kept as written, as this investigation's own station-level reading.

Operative here means the record holds the formula, algorithm or theorem itself, not only a
locator.

| decoder core | mathematics it needs | inventory state | consequence |
|---|---|---|---|
| Huffman scan `S` (A2+A3) | prefix codes, Kraft equality, canonical assignment, implied-model likelihood | `v1:2.3.4.5` lists Algorithm 2.3.4.5H only (Appendix C index); no concept for Huffman, Kraft, prefix or canonical codes | the theorem above had to be built from first principles; nothing to draw on |
| MTF/RLE2 `M` | self-organising lists (move-to-front), bijective base-2 run numerals | `v3:6.1` locator-only; no MTF or self-organising concept | none |
| inverse BWT / LF walk, constructors (`A6*`, `E`) | permutations and their cycles, inverse in place (1.3.3 I/J), sorting/merging, tries/digital search (6.3), interval exchanges | `v1:1.3.3` lists Algorithms A, B, I, J with pages, no content; `v3:5.x`, `v3:6.3` locator-only; `permutation-network` and `perfect-shuffle` are operative but bit-level (registers), not array-level | nothing operative for the permutation atlas's interval-exchange, induction or trie constructors |
| RLE1 + CRC-32 `R` | GF(2)[x] remainders, `x^n mod p`, folding | `cyclic-redundancy-check` operative for CRC-16 by table and MXOR; `v2:4.6.1`–`4.6.4` locator-only, so no polynomial exponentiation, `x^n mod p` jumps or CRC combination | the composition above was derivable, then measured null |
| broadword kernels (RLE1 scans, MTF, bit I/O) | SWAR, zero-byte tests, popcount, bit reversal, endianness, extraction | operative: `swar`, `zero-byte-test`, `sideways-addition`, `bit-reversal`, `endianness`, `bit-extraction-by-delta-shifts`, `rightmost-bit-operations`, `ruler-function` | already standard in `src/` (AVX2 SWAR scans, PCLMULQDQ, BMI2); no unexploited lever found |
| `mor-mxor-instructions` (8×8 GF(2) matrix products) | byte permutations, CRC in eight-byte steps | operative | the x86 analogue (GFNI `GF2P8AFFINEQB`) is absent on the i9-10900K (Comet Lake), so it does not transfer to the target |
| union-find, sparse sets, de Bruijn cycles | possible bookkeeping in constructors | concept records with 0 content items | not usable yet |

**The precise deficiency.** The inventory is operative where TAOCP Volume 4's pre-fascicles
are inventoried with content (§7.1.3 bitwise tricks, BDDs, combinatorial generation,
backtracking, SAT). Every decoder core whose mathematics lives in Volumes 1–3 has unit records
that list Knuth's Appendix C index entries (algorithm letters and pages) with no statements:
Huffman's algorithm and path length (2.3.4.5), permutations (1.3.3), polynomial arithmetic
(4.6), sorting and merging (5.x), self-organising search (6.1) and tries (6.3). It also has no
record for source coding (Kraft–McMillan, prefix codes, redundancy), the Burrows–Wheeler
transform, FM/rank-select or interval exchanges. Those are post-TAOCP or outside it, and they
are the subjects of most of mibz2's current decoder research. This mattered here concretely:
the phase result needed Kraft equality and the implied-model likelihood, and the CRC
composition needed `x^n mod p`, and the inventory held neither in operative form. Content for
`v1:2.3.4.5`, `v1:1.3.3`, `v2:4.6.x` and `v3:6.1` would be the first additions with decoder use.

## Reproduce

```
gcc -O2 -Wall -o pe phase_evidence.c -lm
./pe corpora/wikidata.bz2                                   # frozen configuration
./pe corpora/wikidata.bz2 --dmax 400 --starts 8 --every 4   # 801-hypothesis sensitivity
python3 rle1_run_census.py corpora/wikidata.bz2
```

The analyser fails if any block's decode does not end at a 48-bit magic; all 431 did.
