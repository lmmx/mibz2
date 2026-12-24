# Map part "census-tour": tour-side structural census of Open's first-return tour

Status: IN PROGRESS (checkpoint 1: whole-corpus counts done; exact Open bands via elimination pending).
Scripts and raw outputs: map/census-tour/ (census.py, all233.py, agg.py, streaks.py; out/*.jsonl).

## Early findings (whole corpus, 233 Open blocks unless marked)
- Visits: literal 21,672,913 (81.6% of m, 10.3% of bytes); inline 2-16 B 3,186,535 (12.0%, 8.4%);
  long >16 B 1,708,133 (6.4%, 81.3%).
- Twin-break count reproduced: census convention (word shifted one byte back, L[z] + W(z)[:-1]) gives
  16,478,419 breaks of 26,567,348 adjacent pairs; twins.rs prints 16,478,652 = that + 233 (its unset last
  twin slot per block). With the true forward return word: 14,353,130 breaks; P_1 = 14,353,363 pieces.
- P_1 ~ number of thin L-runs: 99.3% of unbroken pairs have both targets in one thin run (12 blocks).
- Maximal (coalesced) bands: 598,260 vs Open's 827,858 sealed bands.
- 43.2% of all visits are literal visits in streaks >= 32, 98% identifier bytes (statement GUIDs, SHA-1).
