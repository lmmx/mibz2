# INV1 front-joint: the joint front (RawRuns -> Runs 63.54; Syms -> Strips+ThinQ 56.49)

Inventor for cell `front-joint` of `explore--paid-inversion-climb` (wave INV1). Build-free: Python 3 +
numpy on the shared captures only; no compile, no corpus rebuild. Status: **skeleton, in progress**.

## 0. Cell, budgets, holds

- Holes (T.HOLES, direct route, x1 ms after the 3% bar): `RawRuns -> Runs` budget 63.54 (replaces
  scan+Huffman 41.586 + MTF 32.537 = 74.12); `Syms -> ThinQ+Strips` budget 56.49 (replaces MTF 32.537 +
  Pass 1 34.534 = 67.07).
- Live hold: #3940 front-ranks (program-retained-ranks, head 3e28f5db) already fills `Syms -> ThinQ+Strips`
  (MTF front writes Pass 1). Every candidate here is priced on master and on 3e28f5db and builds no second
  Pass-1, run-record or ret_start producer.

## 1. STOPs that bind this cell (read first)

(pending)

## 2. Candidates

(pending)

## 3. Cell conclusion

(pending)
