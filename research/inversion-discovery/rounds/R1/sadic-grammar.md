# R1 sadic-grammar: S-adic Rauzy-Zorich grammar of the retained map with output self-copy expansion

State: RUNNING (skeleton written 2026-12-24; no counts yet).

## Question

Changed premise vs #104 (iterated Open) and rauzy-census (alternative induction orders): run general
right-end Rauzy-Veech induction WITH Zorich batching (acceleration) on the first-return map pi_R
itself (in the coordinate where it is a piecewise translation of its band pieces), down to a small
residual width K; keep the words as SLP rules (pointer pairs, never physically concatenated) and
expand the final short tour by LZ-style self-copies from the output (first occurrence of a
nonterminal expanded recursively; later occurrences one memcpy from the first output location).
Does the charged cost (induction steps + rule creation + expansion copies + RLE1/CRC/stores) beat
the Links->Output (90.61 ms) / ThinQ+Bands->Output (99.60 ms) budgets, or, from the original
r-piece IET, the Runs->Output budget (180.85 ms)?

## Plan

1. Read BRIEF, map/open-structure.md, prices; fix the coordinate for pi_R (band pieces).
2. Python: build pi_R as an IET on a few blocks; run Rauzy-Veech + Zorich batching; count steps,
   rules, residual tour, memcpy calls, bytes per copy, SLP depth for K in {m/2, m/4, ..., ~#bands}.
3. Same on original r-piece IET (LF/psi on runs).
4. Charge with cited prices; compare with hole budgets.

## Mechanism (exact)

Working notes (checkpoint 1, before counts):
- Rauzy-Veech induction needs a SELF-map of one interval. The few-piece form of pi_R in the map
  (tau, D -> I, ~2.5K pieces/block, map/open-structure.md s2) is not a self-map: iterating it as a
  self-map of [0,m) computes tau o tau, not pi_R. The self-map is links = Q o tau (D -> D), whose
  translation pieces are P_DD ~ 0.51-0.53 m (map/open-structure/verify-spread.txt: block 1 P_DD
  47,544 of m 89,874). So the induced object is an IET with ~m/1.9 pieces of mean width ~1.9.
- Right-end step (forward convention): x = last top (domain [W-aw,W)), y = last bottom (image
  [W-bw,W)); new word of the moved/merged piece = word(y) ++ word(x) -> one SLP rule (y, x) per step.
  botWins aw<bw: x moves after y in top, width(y) -= aw; topWins bw<aw: y moves after x in bottom,
  width(x) -= bw; equal: merged piece (dom y, img x), piece count -1. Hence steps >= P0 - P_final >= P0 - K.
- Self-copy expansion of the residual tour (K symbols): opens O = G (every rule reachable), leaves
  = K + G (terminal dictionary copies + repeat memcpys from out). Mark tracked in O(1) per step
  (z* -> f_y^-1(z*), offset += |word(y)|) when the mark point is in the removed interval.

## Exactness

(pending)

## Counts

Checkpoint 2 (block 1 only; 12-block spread running): `sadic.py pir 1`, `sadic.py psi 1`
(raw: sadic-grammar/test-pir-1.jsonl, test-psi-1.jsonl). Every checkpoint's expansion was compared
byte-for-byte with T after the tracked mark rotation: ok at all 14 checkpoints.
- pir (m 89,874, P0 47,544 labelled pieces): K=m/2 -> 26,065 steps (21,465 equal), K=1 -> 59,640
  steps = 0.664 m (47,543 equal = P0-1), Zorich batches 54,667 (mean batch 1.09 steps), rules 59,640,
  depth 55; expansion opens 59,640 + terminal leaves 55,804 + repeat memcpys 3,837 (294 KB).
- psi (r 51,184): K=m -> 68,397 steps (1.34 r; Open's arena needs ~11.5K/block), K=1 -> 92,570 =
  1.809 r; rules 92,570; expansion opens 92,570 + 63,173 one-byte leaves + 29,398 memcpys (837 KB).

## Charged budget

(pending)

## Verdict

(pending)

## Replay

(pending)
