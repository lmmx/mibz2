# R5 two-coordinate-induction (inventor): induction on the non-self-map pair (G, Q), and rules harvested from Open's paid elimination

Status: SKELETON (started 2026-12-24). Build-free; Python 3 + numpy on captures; <= 8 blocks per script.

## Question

psiR = Q o G, with G: D-rank -> I-rank (piecewise affine, ~one piece per band) and Q: I-rank -> D-rank
(thin queue, affine pieces = runs of consecutive D-ranks). census-tour 4.1 bounds any composition over R- or
q-ranks at >= 14.35M pieces per composed step. Seeds left open by R1 sadic-grammar check: (a) induce on the
two-coordinate object (G, Q) that is not a self-map; (b) harvest rules/composed maps from Open's already paid
2,668,970 elimination steps. Test (1) piece counts of G, Q, QoG, GoQ, two-fold and four-fold compositions in
their cheapest coordinates; (2) a Rauzy-type induction alternating G and Q with a cheap stopping set whose
return words cover many visits; (3) what Open's elimination knows at the end and whether a tour can jump with it.

## Plan

1. Read R1 sadic-grammar (+check), compressed-permutation-ops (+check), stops-ledger, prices.
2. Script `pieces.py`: exact transPieces of G, Q, QoG (= psi D->D), GoQ (I->I), (QoG)^2, (QoG)^4 etc. in each
   coordinate pair (D->D, D->I, I->D, I->I), plus mixed-coordinate compositions, on <= 8 blocks (fit + held-out).
3. Derive/measure the two-interval-exchange (alternating) induction: stopping sets, return words, coverage.
4. Inventory of Open's end-of-elimination state (band words, sealed boundaries, node words, tape) and test
   whether any composed map is a by-product; count jumpable visits.
5. Price survivors vs Links->Output 90.61 / Runs->Output 180.85 with map/prices.md rows and P9/P10 realisation.

## Mechanism or bound (exact)

(pending)

## Exactness

(pending)

## Counts

(pending; raw outputs in rounds/R5/two-coordinate-induction/)

## Charged budget

(pending)

## Verdict

(pending)

## Replay

(pending)
