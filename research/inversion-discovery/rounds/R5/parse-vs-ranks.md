# R5 inventor: parse-vs-ranks (an LZ-type parse chosen against forced phrase-end selects)

Status: CHECKPOINT 1 (counts done on 8 blocks; pricing done; write-up in progress). Build-free. Scripts and raw
outputs: `rounds/R5/parse-vs-ranks/` (pvr.py, price.py, small_law.py; out/pvr.jsonl, out/priced.md, out/priced.json).

## Question
R1 phrase-end-ranks excluded 10 GB/s for chase-free arithmetic resume by forced selects: Lemma X forced crossings
min-side H_in/T_in on the greedy LZ77 parse, 13.07M x1 x L2 MLP 1.33 = 17.4 ms vs 11.07 ms (Links->Output cap 28.92
minus the LZ77 copy body 17.85). Its check (point 4) left untested a parse chosen against min(H_in, T_in).
Changed premise: choose the parse (source side/occurrence per phrase, boundaries anywhere, stepping allowed) to
minimise selects instead of z.

## Interim findings (checkpoint 1)
1. Lemma X floor: forced + stepped >= W1 (width-1 rows, heads AND tails) for every parse: x1 10,851,740 = 0.7167 r.
   The exact DP optimum reaches W1 + 0.35% (0.7125 r on 8 blocks); a local "dodge" greedy reaches the same value.
2. NEW first-visit law (proved; exhaustive on 17.7K small strings; exact on 8 blocks): in any gap-arithmetic decoder,
   the first visited row (time >= 1) of every maximal L run is a crossing for EVERY source, or a step. So actual
   selects >= r - [primary row is a singleton run] for every parse. Forced (Lemma X) is the wrong objective: it can be
   cut 17%, actual crossings cannot go below r - 1.
3. R1's stated exclusion is parse-dependent: a parse that steps B-dense stretches (dpL, 0.41 z copies) has forced-LB
   total 25.97 ms < 28.92. Restored by the first-visit law: exact all-parse minimum of selects x 1.33 + copy body =
   28.81 ms (at the cap, everything else free); + minimal (S, Len) 30.70 ms; at the realised P9.3 price 2.85 the
   floor alone is 46.7 ms.

(sections below to be completed)

## Mechanism or bound (exact)
## Exactness
## Counts
## Charged budget
## Verdict
## Replay
