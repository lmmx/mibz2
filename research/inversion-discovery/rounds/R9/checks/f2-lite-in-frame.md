# R9 check: f2-lite-in-frame (adversarial, independent)

Status: FINAL, 2026-12-24. Build-free. Scripts and raw outputs are in rounds/R9/checks/f2-lite-in-frame/:
- `chk.py` (own code; twins tested by direct T byte comparison rather than lcp; text-order CER D=1; list-schedule
  makespan; LZ77 >= 64 B readiness) -> `chk_t8.jsonl`, `chk_t16.jsonl`;
- `hybrid.py` (own cable sim: d1 / line / hybrid / full) -> `hyb_t{8,16}_*.jsonl`.

Blocks are the candidate's 8: fit 53, 101, 137, 165; held-out 229, 263, 313, 375.

**Verdict on the candidate:** the STOP (scoped) is CONFIRMED, at the bar under realisation evidence, with the
typed-hole handoff kept. It is not an impossibility. It is a value non-earn whose sheet margin is thin.

## 1. Recomputed counts (independent code, exact agreement)
| quantity | candidate | this check |
|---|---|---|
| twins / m (T-byte equality + D-adjacent successors) | 0.435 | 0.43499 (identical per block, 8/8) |
| text CER theta 8: skipped / copies / walked / regs | 0.191 m, per block | identical on 8/8 blocks; 0 bad resumes |
| text CER theta 16 skipped / m | 0.170 | 0.1702 (identical 8/8) |
| LZ77 >= 64 B readiness (Open 96-anchor list schedule) | 0.672 (penalty 0.328) | 0.6718 (identical counts) |
| cable D=1 / LINE / full D=15 (theta 8) | 0.191 / 0.198 / 0.284 | 0.1909 / 0.1980 / 0.2836 |
| CER-page theta 16 ledger items (saved stage 12.11; non-copy cost 4.89; V stage 6.25) | as stated | reproduced from the c2_lanesP jsonl |

Makespan check (a missing-charge candidate): Open's lanes are latency-bound, so chase time follows ticks, not total
work. Baseline list-schedule makespan is 1.234x ideal. Measured CER tick saving over work saving is 1.01 (lanes)
and 0.99 (lanesP). Lane imbalance does not inflate the saving.

## 2. Ledger audit
- **Overcharge, small.** The MARK store into the walker page is priced at rand_hop_mlp_open_l3 4.45 (a load
  latency). Pricing it as a store at about 0 gives +0.56 / +0.32 / +0.20 ms (theta 8/16/32). The best CER-page
  point moves from 0.83 to about 0.87 bar at sheet.
- **Unpriced, larger, in the STOP direction.** The CER-page tau (0.103) charges the row-log store and the page
  scan. It does not charge in-loop extraction of the 2 twin bits from the link, OR-ing them into the u16 code, or
  masking them off in spell (about 3 uops per visit). If that work is not hidden in the chase's slack, it costs
  about 0.15 ns per walked visit, or +3.4-3.6 ms, and CER-page goes negative at sheet. This is the same question as
  the candidate's typed hole (tau ~ 0), so it belongs to the handoff and is not a new reopen.
- **Unpriced, in the STOP direction.** Bits-18 blocks have no spare link bits (31/233). The candidate labels this.
- **Class-H bound (section D).** The candidate uses 6.81 ms. Scaling r by m gives 15.74M x 0.45 = 7.08 ms. Not
  decisive: either value leaves < 5 ms before the non-local resume.

## 3. Scope and escapes
- **The "own-line caps useless" claim is partly a clipping artifact.** The LINE variant clamps the D=1 cap at line
  offset 15 too. Every step then breaks a chain with probability about 1/16, which is why LINE does worse than D=1
  at theta 16 (0.127 vs 0.170). A superset design keeps D=1 from the packed bits and adds in-line caps for d >= 2
  (hybrid.py, text-order upper bound). It reaches 0.224 m at theta 8 and 0.182 m at theta 16, against 0.191 and
  0.170.
  - Priced at the candidate's per-copy rates (about 10.8 ns memcpy + 13.1 ns control per copy), the extra saving
    of about 3.2 ns stage per skipped visit nets about -1.3 ms at theta 8 and about +0.1 ms at theta 16. It also
    needs in-loop cap extraction.
  - It does not escape. The conclusion stands; only the stated reason ("useless") is inaccurate.
- **K-sparse flags (not simulated by the candidate)** can recover at most CER-page's readiness loss to immediate
  registration. Lanes CER immediate at tau 0.103 is the upper bound: 0.94-0.96 bar at sheet before page-exit
  refinement, and still < 1 bar at realised 10.
- **Asymmetric acquisition.** The readiness kill uses the seed's 15% line, not value arithmetic. Ready phrases
  keep 7.89 ms at floors (roughly 1.7 bars at stage) with (S, Len) free. They are actually killed by acquisition:
  a target-keyed (S, Len) needs a pre-built table (section D: class H, or the stopped families R1, R3, R7) or a
  walker that knows its target (CER and cables, D-adjacent only, which covers 0.515 of in-set sources). That
  covers the space, but it should be stated as the kill, not readiness.
- **R7 contract.** Agreed: the facts are link-word equalities along the walker's own orbit (class C), delivery is
  chained per lane segment, and anchors break twins. No class-H charge is due. Exactness of copies is
  oracle-confirmed again here (0 bad resumes).

## 4. Verdict
STOP (scoped) holds. The implementable CER-page reaches 0.65-0.83 bar at sheet (0.87 with MARK repriced) and
0.37-0.60 bar at realised 10-15 ns control. The points >= 1 bar (lanes t8 at tau 0.068: 1.06; hidden tracking:
1.23) all assume per-visit bookkeeping is free, which is exactly the typed-hole handoff: a native A/B of the chase
with and without branchless twin tracking, needing tau <= 0.083 ns per visit and control <= 10 ns. That item is
an Open-internal price.
