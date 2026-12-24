# C2 — blind price: Syms->Strips+ThinQ (MTF/RLE2 front writes Pass-1 outputs directly)

Status: IN PROGRESS (counts and shipped-kernel anatomy done; cost model being written). Build-free; blind
to prior outcomes (no frontier/, journal, map/, LEDGER, rounds/, W*/ or other explorations read).

Root: Syms->Strips+ThinQ. Budget 56.49 ms x1 (233 Open blocks, 10t_direct, 0.5.35) = shipped
mtf 32.537 + pass1 34.534 = 67.071 ms minus the 10.58 bar.

## Counts (x1, PRICED from captures scaled by block-costs.tsv; script scratch c2/model.py)
records (front output, cut at 127) 16,320,934 (exact); maximal runs = literals 15.13M; thin runs
(<= 16 rows) 14.38M; thick runs 755,021 (= strips); runs > 127 rows 0.171M; continuation records
1.19M; 64-symbol bitmap words 0.39M.

## Shipped anatomy (disassembly of the base arm binary, pin 10ffe9de)
- front_avx2_u8 fast literal: 25 instructions / ~23 fused uops; emission = 2 byte stores + ptr add +
  cnt[c] RMW (5 uops); runs > 127 take a split loop (7 instr/record).
- process_chunk_slot8_avx2 thin record: 19 instructions / ~17 uops (~4.25 cycles).
- thick record: outlined take_thick with 12-argument stack marshalling (~102 instr + 13 per merged
  continuation record).

(pricing sections follow)
