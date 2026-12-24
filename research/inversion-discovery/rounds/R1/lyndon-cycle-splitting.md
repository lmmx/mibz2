# R1 — lyndon-cycle-splitting (Gessel–Reutenauer / extended-BWT cycle splitting, necklace dedup)

Status: SKELETON (in progress). Owner: inventor subagent, round R1.

## Question
Can a cheap run-space modification of the BWT standard permutation (psi / LF) split the single n-cycle
into many short cycles whose words are conjugacy-class (necklace) representatives that repeat, so that
identical necklaces are decoded once (dedup) and T is recovered exactly by stitching (a few
transpositions at known rows)? Or does the Lyndon/necklace structure of the Wikidata blocks offer any
repeated-cycle saving at all?

## Plan
1. Read BRIEF, literature map, prices map; pin conventions.
2. Derive the exact algebra: transposition of psi at rows (i,j) splits/merges cycles; which
   transpositions keep the result an "interval exchange with few pieces" (run-space modification),
   and which word does each resulting cycle spell (eBWT / Gessel–Reutenauer correspondence).
3. Measure on 6-12 captured blocks: cycle structure after natural cut families (adjacent-row swaps at
   run boundaries; swaps inside equal-byte runs = equal-letter transpositions that keep L unchanged),
   number of cycles, distinct cycle words, dedup ratio.
4. Charge: acquisition of the split rows, decoding each distinct cycle, stitching, verification (CRC).
5. Verdict + next step.

## Mechanism (exact)
TBD

## Exactness
TBD

## Counts
TBD

## Charged budget
TBD

## Verdict
TBD

## Replay
TBD
