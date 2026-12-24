# R4 word-dag: band words as a shared suffix DAG built directly from the strip IET

Status: IN PROGRESS (skeleton, 2026-12-24). Worker: R4 inventor "word-dag".

## Question

Band words total 12,072,613 B x1 (P8/R2 exact); Open's tape puts 32,908,218 B; distinct long words 206,078
(7.5 MB). R2 cut-orbit-bands measured that a content-level suffix trie shares ~50% of per-band spelling steps
(184,834 trie nodes vs 368,904 band floors on 8 blocks) but "needs the words first". Changed premise: build the
trie/DAG without the words, from the strip IET itself (runs + primary row). Characterise shared suffix nodes in
run/piece space, give an algorithm creating each distinct node once, count its events on fresh blocks, say how
spelling reads a word (contiguous or segment list; inline16/long), and charge it against Strips->Bands (39.79 pf).

## Plan

1. Derive the characterisation: when do two band paths (R-row x -> thick rows -> exit row y in J = LF(R)) share
   a word suffix as a function of (F-piece, LF(R)-block) sequences; relation to R2's backward tower (shares only
   same-root same-ancestry: 17.7%) and to the content trie (50%).
2. Count on fresh fit + held-out blocks: tower floors, content-trie nodes, piece-space DAG nodes, merge events.
3. Price every operation (map/prices.md rows, P9 realisation factor for interval-walk events).
4. Verdict.

## Mechanism or bound (exact)

(pending)

## Exactness

(pending)

## Counts

(pending)

## Charged budget

(pending)

## Verdict

(pending)

## Replay

(pending)
