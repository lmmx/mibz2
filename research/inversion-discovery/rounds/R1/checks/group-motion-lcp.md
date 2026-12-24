# R1 check / group-motion-lcp — independent adversarial check

Status: RUNNING (skeleton) 2026-12-24. Build-free. Checker scripts/outputs: `rounds/R1/checks/group-motion-lcp-check/`.

## Question
Refute or confirm the candidate's CONDITIONAL verdict (V5-D, direct route, under A1) and its STOP verdicts.
(1) exactness: laws G1-G7, V5-D certification lemma, locatability recurrence, COPY-link resume, primary row,
periodic blocks, RLE1 seams, CRC; small exhaustive binary/ternary blocks with every origPtr.
(2) charging: every operation from runs + primary not charged; recompute decisive counts on >= 3 captured blocks;
recompute charged cost and saving against the right hole budget.

## Plan
1. Read candidate file, scripts, BRIEF, map/prices.md.
2. Exhaustive small-block checks of G4/G6/G7 and the band certification lemma (Python reference).
3. Recompute greedy4 counts independently on >= 3 blocks.
4. Recompute price ledger; identify uncharged items; compare against correct budget/bar.

## Progress
(none yet)
