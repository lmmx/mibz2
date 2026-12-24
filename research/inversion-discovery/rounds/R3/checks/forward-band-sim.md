# R3 check: forward-band-sim (adversarial, independent)

Status: IN PROGRESS (2026-12-24). Checker: R3 adversarial check of `rounds/R3/forward-band-sim.md`.
Scripts and raw outputs: `rounds/R3/checks/forward-band-sim/` (ftk.py = checker's own FT + Open replay; run_blocks.py;
exhaust.py; agg.py).

## Question
Refute or confirm: V0 (P8 formalised) exact; V1 STOP; FT (forward interval tower) exact and CONDITIONAL at Tier B
37.64 ms vs Strips->Bands 39.79 pf (margin 2.15 ms, break-even 6.80 ns/event, allowance A-ev 6.19 ns).

## Progress (checkpoint 1)
- The candidate never implemented FT's actual kernel. `ftower.tower` steps piece by piece; the precomposed records
  (zadd/leaf/chain), the idx6 8-wide window at root and remainder lookups, and the re-looked-up remainders are
  specified only. The checker implemented them from runs + p (ftk.py, pure Python, no LF/psi/sa).
- Fresh blocks fit 3, 61, 136, 186 and held-out 233, 280, 332, 395: FT bands == Open replay (replay == block-costs.tsv
  on 10 columns), runs-only piece table == LF, tour through FT's bands == T, RLE1 + CRC == stored CRC, 24 alternative
  primaries inside thick runs also equal. No window overflow, no rigid cycle.
- Counts (8 fresh blocks, exact kernel lookups): all kernel events 1.218x Open steps (candidate 1.26x); x1 3.13-3.44M
  (candidate 3.372M). Counts CONFIRMED within ~5%.
- Not reported by the candidate: FT emits bands in D order; 22.6% of adjacent emitted bands descend in I, so the shipped
  wiring (per-bucket sequential queue cursor, `Band` stores only the I-end) needs a reorder. Uncharged.
