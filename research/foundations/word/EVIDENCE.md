# §140 · Why equal prefix likelihood can miss a strong test of the phase

These notes revisit [the December 4 evidence study](../../explorations/knuth-phase-evidence-bound/README.md), especially item 5 of its theorem. All checks below are on its original compressed copy. I agree about the likelihood for a given parse in the implied model. The extra constraint here comes from the legal extent of an encoding. No change to the earlier scoring measurements or STOP is implied.

An entropy symbol is a digit A or B, a move, or an end. Ignore **all** dictionary information. A digit streak $d_0,\ldots,d_{t-1}$, with digits 1 and 2, asks for
$$
 W=\sum_{i<t}d_i2^i,\qquad 2^t-1\le W\le 2^{t+1}-2
$$
positions before RLE1. A move asks for one. Start the exponent at zero even when entering an unknown ongoing streak. Continue to reset it only on moves. The accumulated demand is a lower bound regardless of any earlier parse. If it exceeds the header bound B no extension in either direction is legal. A single 20-digit streak already exceeds 900,000. With a proposed preceding symbol count h, also add h. If the final compressed extent is given and there are b bits remaining to it, add at least $\max(0,\lceil b/L\rceil-1)$ for a maximum code length L, allowing for one EOB. None of these tests uses the true symbol count, true output length, table construction strategy, primary or checksums. They apply before paying for the MTF and inverse.

A different, quantitative source of evidence is visible directly from the codebook. Complete canonical tables on independent fair bits give i.i.d. symbols of probabilities $2^{-\ell}$. For a **fixed** table whose digit probability is q, conditional on a new opportunity to start a streak, the probability of needing at least $2^t-1$ positions in that streak is exactly $q^t$. In particular the expected demand for this idealized unlimited streak is infinite as soon as $2q\ge1$, from summing $(2q)^t$ up to a constant. A finite group and a changing table truncate or alter the law. There is no infinite demand in the real decoder. More generally for any fixed sequence of tables, conditioned just on the existence of a parse up to an end row or prescribed bit bound one must take care with selection effects. On unlimited fair independent bits, at specified symbol indices with digit probabilities $q_i$, the probability of all digits is the product, until EOB (or extend the independent decoding artificially past EOB). The correct finite restricted law is conditioned on practicality of the entire expansion. The equality of unconditioned likelihoods does not remove this information about feasibility. No independence assumption enters the exclusion itself.

New trusted parser phase.hpp. Check every actual header, every decoded entropy symbol and MTF byte alphabet in use against the separate Rust observation and reconstruct every actual input boundary, combined stream CRC and L length. All 431 blocks, 24,979,299 symbols, 93,636,008 payload bits, 209,706,557 pre-RLE1 bytes and 9,830,783 run digits. Every one of the 1,606 tables referenced by a selector is complete. 190 unreferenced tables. Census by table in phase_mass.csv. 3,595,992 symbols at $(\ell_A,\ell_B)$ equal to $(1,2)$ or $(2,1)$. In **every one** of these tables the two codewords, disregarding order, are 0 and 10. Those occurrences produce 101,949,800 row positions, almost half the entire demand. No digit streak in the true data exceeds 14. The 6,151,153 symbols using (2,2) and the 1,533,383 using (1,3) also have at least critical digit probabilities.

### Replay with the exact December 4 starts

phase_contra.cpp. Zero-based every fourth block with more than 200 entropy symbols. Reproduce the LCG, true-boundary starts and symbol shift ranges of the primary and sensitivity rows. In particular the old wrong-step, alignment and EOB counters are **identical** at both widths (phase_counts.txt). The previous 1,948 and 14,837 premature EOB observations were across capped attempts, including near the ends. Now additionally take a fixed horizon H considering only starts with at least H true non-EOB tokens remaining. Count wrong indices only. To isolate a genuinely new exclusion, first admit only hypotheses that can read H ordinary-or-digit symbols **without** EOB, selector exhaustion or running off the supplied compressed extent. No claim that every EOB discarded this way would itself prove a contradiction without knowing whether it ended at the right bit. Then count those that exceed B=900,000 **within those H symbols alone**. Third, take the stronger necessary condition with the minimum reserves described above. Details and controls in phase_contra.csv.

radius | H | wrong | ordinary tests stop | **new excess** | one streak suffices | kept even with reserves
---:|---:|---:|---:|---:|---:|---:
25 | 50 | 71,600 | 43 | 93 | 93 | 71,463
25 | 500 | 70,150 | 88 | 1,414 | 1,403 | 68,597
25 | 5,000 | 67,600 | 887 | 12,496 | 11,853 | 53,997
400 | 50 | 285,600 | 2,778 | 1,771 | 1,747 | 280,833
400 | 500 | 280,800 | 2,270 | 19,810 | 19,679 | 258,546
400 | 5,000 | 276,000 | 11,361 | 112,689 | 106,798 | 150,885

At 5,000 the unqualified added eliminations are 18.49% and 40.83% of all wrong indices respectively. Even the weak length-only threshold of 20 digits is met on 11,592 and 104,508. Giving a heroically informed additional test the **true number of row positions already spoken for** would raise the unqualified counts to 14,213 and 120,394. A control only. None of the 1,352 or 345 respective starts at 5,000 was identified uniquely by the new excess test. At least four wrong candidates survive it for every such start. An earlier hypothesis that has merged into the true state remains relevant to the past if its instructions have not been settled or its earlier demand was impossible.

So one negative claim does need correction. Completeness alone does not make EOB the only hard exclusion, even at high frequency on the very hypotheses which supplied that conclusion. This result lends **no support** to paying to decode 51 or 801 variants. Most of the contrary evidence is in a 20–40 bit pattern. Can it be acquired without those speculative decodes?

## §141 · The raw obstruction and what can be known locally

One block, one complete table T with digits {0,10}. Write W for the maximum code length. A *witness* [x,y] starts and ends on zero bits, contains exactly 20 zeros and has no consecutive ones. Its length is in [20,39]. Look behind the first zero to determine when it must end a digit in a T-parse from a bit $a\le x$. If it does, and through y the code stays T, those 20 zeros terminate **20 consecutive digit symbols**. This follows just by cutting at each zero. Every other code starts 11. EOB inside earlier words can only invalidate such a non-end parse.

1. Generate all witnesses with word operations on 32 consecutive potential starts. Discard starts at ones and starts where the next 19 adjacent pairs include 11. Test the surviving candidates by taking the low end of the first 11, counting the zeros up to those bits or the first 39 bits, whichever is shorter. Select the twentieth if present. A 56-bit safe slice suffices on both reads. phase_islands.hpp has a separate bit-serial check.
2. For each x record a mask of earlier possible starts a that would fail to consume x as a digit. The start x itself always succeeds. From a take one table word of length d. If it eats x, use its type. Otherwise copy the answer from $a+d$. Keep up to 64 bits. After W consecutive good starts **every earlier start is good**, by induction using the maximum permitted jump. If the start of the payload has not been reached and no such window is found, refuse earlier starts. This rule has one-sided error, including before any agreement on the dictionary.
3. Suppose a putative schedule requires u non-EOB symbols in T beginning at a. A sufficient condition to reject this schedule is a successful x with $x-a+20\le u$. A better threshold replaces $x-a$ by the number of zeros plus the number of ones divided by W and rounded down in $[a,x)$. A word disjointly packed into this interval either takes one zero or is $1^W$ (the last code of a complete canonical table). Even if the first digit ending at x starts at $x-1$, this bounds all earlier complete words from a. The price is monotone in both endpoints. Equivalently, subtract coordinates $i+(W-1)\operatorname{rank}_0(i)$ and divide by W. The best such **packing bound with arbitrary gaps** counts one per zero plus the sum of floors separately over the runs of ones. It is attained by simply taking all the zeros individually and packing $1^W$ in those runs. This is a local calculation. No alignment of the previous table or expected length distribution is being assumed.
4. A whole rectangle of possible starting bits can be excluded by one mask intersection. For every $a\in[l,r]$, suffice that $r\le x$, that the mask has no exceptions for $a\in[l,r]$ and covers the interval, and that even l meets the cost threshold.

**Correction during construction.** The first attempted stopping rule used W−1 good starts. Both direct audits aborted on block 180, table 2, x = 40,553,589 bits absolute. W = 13. After testing back 28 positions the bad mask was 64512. A start at distance 29 took a 13-bit word straight to distance 16, a bad start. Twelve good starts are insufficient. The full width is necessary in that argument. Counts here use only the corrected rule.

test_islands.cpp. All blocks of one pin. The coarse filter on 2,926,090 windows passes 2,132,261 positions for an exact scan, yielding 938,885 witnesses, exactly the scalar list. 521,569 have a table of this shape in use somewhere in the same block. At 187 tables this is 551,924 profiles at a cost of **14,143,647** dependent single-word table probes in the backwards extensions (dependencies on nearer mask bits, addresses consecutive). 396,218 all good, 419,169 fully settled, 132,755 partial. Compared independently to direct decoding from distances 1 through 256 or the boundary, 141,288,748 comparisons, including the mandated abstentions. No true homogeneous non-EOB segment is excluded.

As an independent control take **every** start at any single bit of every such payload under each such table and retain the cases able to parse k non-EOB tokens. Count the starts with 20 consecutive digits in the k tokens by an independent backwards dynamic program. Compare guard success given the actual ending bit as well as the thresholds which do not need it. The last column counts contiguous intervals of successful starts for the aggregate weighted threshold, breaking at all ineligible starts.

k | eligible | 20 | witnessed with end | weighted | plain | intervals
---:|---:|---:|---:|---:|---:|---:
20 | 66,065,053 | 792,795 | 792,795 | 792,795 | 551,924 | 71,448
50 | 66,013,724 | 4,160,852 | 4,160,851 | 3,256,980 | 2,097,624 | 72,884
100 | 65,930,286 | 9,156,776 | 9,156,772 | 7,007,304 | 4,317,364 | 63,358
500 | 65,291,316 | 33,827,636 | 33,827,636 | 27,266,897 | 17,493,767 | 35,156

See test_islands.txt. Very high accuracy given the end does not imply useful prediction of the end. Most of those alternative bit starts would **never** be posed. There are even more transitions of the truth value after combining two or more table choices. The count of probes for all those profiles is already on the scale of the actual number of output runs. A large family of negative certificates is an invitation to ask whether there is a *positive action* of comparable locality.

## §142 · Wrong table phases, with an allowance for not knowing the bit phase

One more control on §140. For each proposed shifted parse take its maximal stretches of constant table inside the first 5,000 non-end tokens. Give the guard the **start bit of each such stretch** and the number u of non-end tokens required from it. In the tolerance row replace the bit by the closed interval of possible starts ±d around it, clipped to the payload. Require a single witness which excludes *every* start in this interval. No proposed end bit enters these decisions. Budget, table and starting group are known. Compare on the very same alternative parses as before, after the same ordinary stops, counting a wrong hypothesis once if *any* of its stretches qualifies.

excluded by | radius 25 | radius 400
:---|---:|---:
local demand | 12,496 | 112,689
at least 20 digits | 11,592 | 104,508
20 in a single {0,10} stretch | 9,229 | 86,282
profile given ending bit | 9,229 | 86,282
plain before ending bit | 6,584 | 53,633
aggregate price | 7,844 | 73,150
packing price | 8,007 | 75,496
packing ±8 | 6,719 | 69,441
packing ±25 | 4,333 | 54,166
packing ±50 | 2,830 | 42,502
packing ±100 | 1,248 | 25,888

phase_panel.cpp, phase_panel.txt. In development I stopped looking at witnesses beyond the actual end, justified because such a witness cannot pass the price bounds. Repeated removing even that information, with assertions against a separate exact parse. Same exclusion counts. 577,829 and 2,777,111 witness probes for 323,821 and 1,295,851 candidate {0,10} stretches respectively (these work counters after ordinary stops), on top of the price of **knowing where the stretches begin**. Profiles on the whole copy as in §141. There is thus real exclusion power and a severe limitation even under free provision of these positions. Is it meaningful to view the positions themselves as the unknowns? The positive object at one agreeable bit may be a whole ordered instruction sequence with no such intervening observations.
