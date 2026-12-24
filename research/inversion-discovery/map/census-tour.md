# Map part "census-tour": tour-side structural census of Open's first-return tour

Status: SKELETON (in progress). Owner of this file: census-tour worker. Scripts: map/census-tour/.

## Question
Exact facts about Open's first-return tour (retained rows m, return words) on captured blocks:
visit word-length classes, literal streaks, single-literal rows, band/piece itinerary, piece counts
P_k of pi_R^k (k=1..8), non-first visits of k-cylinders at k-aligned steps, LZ77 phrase count of the
itinerary, co-travel of strands at rank offset d, and the typed-hole adjacent-pair break count.

## Plan
1. Pin definitions (tools/blocks.py open_retained/tour; Open's band definition from source).
2. Sample 6 fit + 6 held-out blocks spread over m/n; whole corpus where vectorised and cheap.
3. Write exact counts, then derive decision-relevant facts.

## Results
(pending)
