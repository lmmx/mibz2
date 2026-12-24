# Check: R7 run-signature-sources (independent adversarial)

State: FINAL (2026-12-24), round R7, checker, build-free. Scripts/outputs: `rounds/R7/checks/run-signature-sources/`
(dp_sym.py -> dp_sym.out, dp_sym10.jsonl; price_sym.py -> price_sym.out). Blocks: inventor's 8 (fit 11,43,93,118;
held-out 223,257,297,327) plus fresh fit 27 and held-out 240.

## Verdict on the claim

**STOP (cost bound) CONFIRMED, with two corrections to stated numbers.** The scoped IMPOSSIBILITY is sound but
weak: it is the statement that window equality is depth-1 information (Lean `agree_succ`, `lf_offset` check
with standard axioms only, no `sorry`), witnessed by 24 valid single-cycle fooling columns at W = 1, 2, 4. Its
"any W" wording holds only for windows that do not cover the LF(z)/LF(z') neighbourhood, which is exactly a
target-side read at level 2; that is the claim's own scope, so no escape.

## What I recomputed

1. **price.py arithmetic** reproduces every table entry from the jsonl (scale fm 31.426, fr 32.284).
2. **Greedy vs optimal copy choice.** A DP optimum (free variant, upper bound on strict) raises skip/m by only
   1-3% (W=1 prev: greedy free 0.1643 -> DP 0.1657 on the 8 blocks). Not material.
3. **Missed candidate: the nearest LATER equal window.** greedy.py/robust.py use only the nearest earlier
   window (prev_same). The pairing is symmetric, and a backward tour needs only sa[z'] > sa[z], which row order
   does not decide. Adding the next partner (one reverse scattered store per run in Pass 1, which Model C
   already charges as "reverse" r x 0.214 without using it) gives, on 10 blocks, strict skip/m 0.25-0.36
   versus 0.13-0.20 (8-block aggregate 0.3127 vs 0.1578, x1.98; fit and held-out alike; fresh 27/240 agree).
   - Model C (exact) ceiling becomes **14.36 ms**, so the stated "7.25, below 8.05 before any cost" is a
     property of the earlier-only variant, not of run-signature sources (q=4 already showed 11.56).
   - Model C symmetric, itemised (inventor's prices): gross 14.36, compare -2.54, copies -3.61, pull
     registration -3.91, reverse -3.24, table (COND-A fused, generous for a two-direction table) -4.27,
     store -2.06: **net -5.26 ms**. With registration and reverse both free: **+1.88 ms** < 8.05.
   - This is the best exact variant I found; it replaces -9.16 as "best exact visit net" (-5.26 realistic,
     +1.88 absolute ceiling under free registration/reverse).
4. **Model F floor is understated.** Symmetric W=1 Model F floor (DP-free skip 0.3384, gross 28.43; copies
   with hop 6.66; registration 3.76; table 4.27; store 2.06; reverse 3.24) is about **+8.4 ms**, not "at most
   +2.66". It is marginally above the bar, but only with free certification/resume/selection/verification,
   which the fooling pairs show is unsound (not exact on valid inputs; CRC cannot certify). Does not affect
   the verdict; the sentence "free-certification ceilings leave at most +2.66" should be corrected.
5. **Construction.** Zero-cost ceiling 15.94 minus table and word copies (4.46) leaves 11.48 > 8.05; it is the
   walk-step price that kills it. Break-even step price is (15.94-4.46-8.05)/9.69M = **0.35 ns/step** (until
   success) or 0.06 ns/step (first only), below rand_hop_mlp_open_l1 (0.67) and far below P10.2's ~6 ns
   dependent step, and the band skipping is itself granted. Count-share attribution (0.333) is more generous
   than word-length share (0.270). Sound.

## Strongest objection

The decisive "ceiling below the bar before any cost" is an artefact of the earlier-only partner; with the
symmetric partner the exact ceiling is 14.36 ms and the stop rests on charges (registration, reverse
pointers, table, compare, copies). It still holds by >= 6 ms margin under the most generous exact grants
(+1.88 vs 8.05), so STOP stands; the escape would need certification cheaper than one compare per copied visit
AND free registration AND an L1-fused two-direction table, and would still be ~6 ms short.

## Overlaps named

R6 mtf-window (Law A, swap/repair reused), R1 cylinder-copies (Model F accounting), R5 parse-vs-ranks
(chase-free resume), R7 pair-quotient-induction (also STOP; both reduce to per-level target-side rank work).
