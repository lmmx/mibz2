# Adversarial check: R1 oracle-price-list (checker, 2026-12-24)

Status: RUNNING (skeleton). Checker scripts and raw outputs: `rounds/R1/checks/oracle-price-list/`.

## Question
Refute or confirm the candidate `rounds/R1/oracle-price-list.md` (price list of oracle representations;
verdict CONDITIONAL: only a full left-to-right copy parse acquired from runs + primary alone survives,
A_max = 146.76 ms pf = 9.69 ns/run).

## Plan
1. Exactness: re-verify the LZ77 parse (z), LZ-End, Phi-BMS claims on small exhaustive binary/ternary
   blocks (every origPtr), periodic blocks, RLE1 seams; check the copy decoder semantics (overlap,
   primary row, periodic T = u^k).
2. Charging: list operations not charged (free ranks, anchors, oracle metadata, table builds, memory
   traffic, mispredictions, RLE1/CRC, first touch, parse decoding/entropy, record reads).
3. Recompute decisive counts (z, length classes, source-distance classes, m, long visits) on >= 3
   captured blocks independently.
4. Recompute K_class, V, A_max against the right hole budget (Runs -> Output 180.85 pf / 260.99 di).

## Progress
(none yet)
