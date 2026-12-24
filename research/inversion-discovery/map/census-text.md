# Map part "census-text": text-side structural census (Wikidata x1 captures)

Status: IN PROGRESS (skeleton written 2026-12-24). Scripts: map/census-text/. Oracles used: T, sa, lcp, isa
(ANALYSIS ONLY - every number below is a property of the text, not a free decoder input).

## Question
Exact text-side structural facts on captured Wikidata blocks that later mechanisms will price against:
LZ77 greedy z and mean length (rotation SA, PSV/NSV in rank order; cyclic approximation noted), lex-parse
size, Phi-phrase count (= r) and length distribution, LCP distribution and irreducible LCPs (count, sum),
periodic-stretch coverage (smallest period q <= 64, length >= 2q), long-repeat coverage, repeat multiplicity
profile (positions in thin L-runs of width 1, 2-16, >16), RLE1 seam count, and for LZ77 phrases: source rank
distance |isa[src]-isa[dst]| and how often phrase END falls on an Open retained row, a run head, or a thin-run
boundary.

## Plan
1. Choose 6 fit + 6 held-out blocks spread over m/n (B.split()).
2. Vectorised numpy per measure; whole-233 only for cheap measures (runs, RLE1, retained rows).
3. Tables + decision-relevant facts.

## Results
(pending)
