# Check: R3 adaptive-retained-set (STOP claim)

State: **FINAL (2026-12-24). Verdict: STOP sound at cited prices. It is a price-hinged scoped stop, not a
structural impossibility.** The reopen condition the candidate states is correct and is the right native
micro-measurement.

## What was checked
- **Arithmetic of C5/C7 (union 16, K = 8)** from `contract4_*.jsonl`. links 68,153 x 15.243 x 7.4 = 7.69 ms;
  records 46,295 x 15.243 x 5.92 = 4.18; wiring bands 31,554 x 15.243 x 3.76 = 1.81; rule 0.282 x ~14.2M
  thin runs = 4.01; visits 7.06M x 2.777 = 19.60. Bar margin 8.05 / 7.06M = 1.14 ns. All correct.
- **Independent recount.** I wrote my own band criterion and link count (`checks/adaptive-retained-set/recount.py`),
  without importing arsim.
  - On 13 and 240 it reproduces the candidate exactly: removed visits, d_long, d_bands, created, new_words,
    bytes and links.
  - Fresh 8, none used by the candidate: fit 3, 67, 110, 186 and held-out 251, 278, 289, 376. Pooled, at the
    candidate's base prices:

| per removed visit (ns) | save | long | link | rec | wire | probe | rule | trim+words | margin | need |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| fresh 8 (pool) | 2.777 | +0.35 | 1.24 | 0.62 | 0.27 | 0.16 | 0.58 | 0.10 | **0.17** | **1.15** |
| 3, 67, 251, 289 | | +0.44 | 1.16 | 0.51 | 0.21 | 0.14 | 0.44 | 0.09 | 0.66 | 0.95 |
| 110, 186, 278, 376 | | +0.26 | 1.32 | 0.72 | 0.33 | 0.17 | 0.72 | 0.11 | -0.34 | 1.36 |

  - These blocks remove 26.3% of visits (candidate: 26.6%).
  - With F (free width test) the pooled margin is 0.75 ns, short of the 1.15 needed. Adding records at
    4.17 ns gives about 0.93, still short. Adding links at 5.0 ns as well gives about 1.33, which clears.
  - This matches the candidate's C6 ordering exactly.
- **Bound rigour.** The link count (one composition per new band per removed R-row inside its word) is a
  lower bound on the composition work: a piece cannot be shared, because psi is bijective. Using a lower
  bound makes the stop conservative. The M1 joint numbers are full recomputations; I did not re-derive
  them, but they are dominated anyway, because the oracle is at -3.0 to -3.4 ms once fully charged.

## Caveats (none overturns the stop)
1. **Block heterogeneity is large.** On 3, 67, 251 and 289, allowance F alone would clear the per-visit need.
   The pool does not. A per-block on/off rule, fed by pass-1 counts, can only take positive parts. At base
   prices no fresh block's margin reaches its need.
2. **Unmodelled spelling cost.** The bytes of S rows move from inline spells into tape-spelled concatenated
   words, and that per-byte cost is not modelled. It is likely adverse or neutral.
3. **The spell m-share credit is a stale regression share.** Without it every variant loses. This makes the
   stop stronger, not weaker.

## Changed premise that would escape
None at cited prices. The one live escape is a price, not a mechanism: realise the composition link as a
band-start rank lookup plus a translation, batched over independent bands. It would need to cost <= 6 ns
all-in, with the width test fused into pass 1's existing thin compare (one extra compare and an S-bitmap
write per S run, already charged as trim). If a native kernel measures it at <= 6 ns, M2 reopens with
about 2 ms of headroom. At >= 8 ns (P9's interval-walk event), M2 is closed.
