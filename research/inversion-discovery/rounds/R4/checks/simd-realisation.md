# R4 check: simd-realisation (independent adversarial check)

Status: FINAL (2026-12-24). Build-free (Python 3 + numpy). Scripts and raw outputs:
research/inversion-discovery/rounds/R4/checks/simd-realisation/. Own code: the recount does not import the
candidate's bal.py; the only candidate code re-run is its scheduler split2.py, on fresh blocks, to test transfer.

## Verdict (for the principal)
- **P8-SIMD (K-T16/K-T8): CONDITIONAL not sustained. STOP at realistic prices.**
  - The right budget is the V6 Strips->Bands budget, 35.28 (replaced 43.33; RANKING-2 K2, used by P10.3). The
    candidate uses the stale 39.79.
  - At 35.28 the candidate's own realistic tier M fails by 4.87 ms. With fresh-block drain it fails by 6.08 ms and
    saves 0.24 bar.
  - Its only passing tier, F, prices a lane-step at exactly one MLP L2 hop (1.33 ns). That is the allowance P9
    flags. With P9.3's realised price of 2.85 ns per event, every fixed-cost set loses to Open: 49.6-67.3 ms
    against 35.28, 0.78-2.98 bars worse than Open.
  - The break-even walk price at V6 is 1.30 ns per lane-step with the candidate's M fixed costs and 1.70 with its F
    fixed costs. With the principal's measured fixed costs it is 1.42-1.56 (optimised table) or 0.37-0.65 (current
    build). All of these are at or below the MLP row, and 0.13-0.6 of the realised SIMD price.
  - A >= 1-bar saving needs several unmeasured allowances at once: a gather-free K-T kernel at <= ~1.4-1.7 ns per
    lane-step, the F-tier or "optimised ~5 ns/piece" table, and two blocks in flight. Even then it saves only
    1.15-1.57 bars.
  - This agrees with P10.4's cap of about 1 bar for the forward family. The VM paired-ratio rule, properly paired,
    rejects the walk16 form at V6.
- **Exactness: holds for the mechanism. The stated 16-B record contract is incomplete.**
  - tgt:16 is an absolute sub-piece index, so it needs a guard of at most 65,536 sub-pieces per block in addition to
    the width guard.
  - Legal counterexample N2: 69,457 sub-pieces, every width <= 70. It passes the stated check and overflows tgt.
  - Wikidata is unaffected: at most 7,612 sub-pieces and at most 26,808 rows per piece in the 15 blocks checked.
- **R2 tower on AVX2: STOP confirmed, and stronger at V6.** Every realisation except Tier B under A1-A4 fails
  35.28. P9.3 and P10.3 already exclude A1.
- **R1 lazy claim: CONDITIONAL, unchanged.** With P9's 1.7-2x scalar realisation factor, the 7 added uops cost
  0.61-0.72 ns per walked step exposed. Surviving needs 55-62% of them hidden with hot scratch, or 79-82% with DRAM
  scratch (the candidate says 23% / 64%).

## Exactness attack (all passed; one contract defect)
`ktsim.py` simulates the mechanism itself, not the glue law. All R-components run in parallel and event-driven.
Each step does the following:
- Find the sub-piece s of y and its ORIGINAL piece P.
- Update dr = min(dr, end(P) - 1 - y) and dl = min(dl, y - start(P)), with one lookup.
- Stop at an LF(R) block. Otherwise assert that the next sub-piece is tgt(s) + c with 0 <= c <= 3.
- On termination, restart at x' = x + dr + 1.

`exact.py` then decodes the whole block. It takes the band words and terminal rows, follows the tour of retained
rows from p (the successor of row x+i is psi[y_term + i] = Q_a[I + i], i.e. Open's wiring), and compares with the
captured T, which is used only to verify.

| test | blocks / case | result |
|---|---|---|
| bands == Open (count, short, long); sum(dr+1) == m; dl == 0 at serial starts | fresh fit 3 67 132 186, held-out 223 289 357 411 | 8/8 (29,680 bands) |
| same, p inside a thick run | 54 (p = run tail), 63 101 216 231 303 415 (p interior) | 7/7 |
| full decode == T | the 15 blocks above | 15/15; tour visits == m |
| K=3 window c in [0,3] on every executed step | 15 blocks | 100% (fresh: 66.2 / 21.2 / 11.3 / 1.4%) |
| restart sub-piece distance bpid[x'] - bpid[x] | 9,776 fresh restarts (+7 blocks) | always 0 or 1 |
| left-margin seeds: [s-dl, s+dr] == serial band containing s | 7,178 (X=64) + 781 (X=256) fresh seeds, + 7 blocks | 100% |
| periodic u^3 (all rows retained), u^40 (R = {p}) | synthetic, index tie order | terminates; the tour closes after one period; R1 gcd repeat == T |
| W1: header + (aaaa\xfb)^70000 + tail (legal pre-RLE1) | n = 470,000 | exact. The piece is 140,000 rows wide, so the u16 width fallback is mandatory (the candidate states it) |
| N2: 2,647 random 20-byte tokens x 17 (legal) | n = 899,980 | exact. **69,457 sub-pieces > 65,536 with max width 70**: tgt:16 overflows and the stated width check does not catch it |

**Why the restart is always within one sub-piece.**
- Every balancing cut at step s is the preimage of a start at step s+1. If that start is not original, it lies
  inside an original strip piece, which was itself cut at the preimage of a start at step s+2, and so on. The
  creation rounds decrease along this chain, so it ends at an ORIGINAL start before either row terminates.
- So no band spans a sub-piece cut, and x' = x + dr + 1 is in the same sub-piece as x or the next one.
- Two consequences:
  - The candidate's "16-B load + 3 compares" restart is exact; one compare would do.
  - Margins on ORIGINAL ends equal sub-piece margins for balancing cuts. `subend.py` confirms that the band lists
    are identical on blocks 3, 223, 54 and 357. Original ends are needed only for cap or other artificial cuts,
    which then cannot use u16 mend/lst. So the fallback must be 32-B records, not cap-splitting.

**Contract fix.**
- Add "sub-pieces <= 65,536" to the table-build check, with the 32-B fallback.
- Without it, a truncated tgt still passes the stated bound "tgt + 3 <= padded length". The walk then silently
  takes wrong transitions, and the stored CRC rejects a legal block. That is wrong behaviour, and a B5 safety
  argument item.
- The other cases need no change:
  - RLE1 seams and CRC sit downstream and are unchanged.
  - Bucket boundaries are piece starts inside images; the window handles them, and they were exercised.

## Recounts on 8 fresh blocks (own code; not the inventor's 45 97 122 170 249 333 383 388)
| quantity | fresh 8 (this check) | candidate's 8 | x1 used in pricing |
|---|---:|---:|---:|
| bands (== Open) | 29,680 | 30,773 | 827,858 |
| literal fraction | 0.566 | 0.539 | 0.554 |
| lookups / lane-steps | 424,128 / 407,328 | 440,271 / 423,681 | 12,072,613 / 11,613,622 |
| steps / m | 0.466 | - | 0.423 |
| K=3 balancing: new pieces, growth, rounds | 2,919, 1.063x, 3-4 | 3,260, 1.070x, 3-4 | 1.065x (P9.3) |
| max-fill variant (cut at u4, u8: parts keep <= 3) | 2,189, 1.047x | - | - |
| drain W1, no seeds, 8 / 16 lanes | +0.683 / +1.171 | +0.933 / +1.60 | - |
| drain, candidate's scheduler, F config G1 W2 X=256 | **+0.070** | +0.016 | |
| drain, M config G2 W2 X=128 | **+0.111** | +0.052 | |
| drain, R config G1 W1 X=64 | +0.136 | +0.177 | |
| best W1 with 16 lanes (G2 W1 X=64) | +0.268 | +0.294 | |
| straddle walk lane-steps, X = 64 / 256 | 17.1% / 2.7% | 16.3% / 2.3% (dup) | |
| per band: P(literal), P(last in component) | 0.566, 0.671 | | |
| first-order min error per band (literal, last) | 0.20, 0.28 | | |
| any-terminal exits per band (8 / 16 lanes) | 0.389 / 0.345 | | |

- The F and M drain configurations were chosen in-sample. On fresh blocks their waste is 4.4x and 2.1x higher.
- Refill control entropy is consistent with the candidate's 1.0-1.25 mispredicts per band.

## Uncharged or under-charged items
1. **Budget.** The candidate uses the stale 39.79. The right budget is V6 35.28 (RANKING-2 K2/W3-3: "reprice P8-SIMD
   ... against the V6 budget 35.28").
2. **Walk price, P9 not applied.**
   - The tiers F 1.33, M 1.77 and R 1.99 are all below P9.3's measured exact-AVX2 interval walk, 2.82-2.88 ns per
     lookup. P9.3 directs that this figure be used as the realised price, and RANKING-2 K5 uses it so for the
     tower.
   - K-T's single-load design is unmeasured: a uop count plus an x1.6 factor applied only to the non-memory part.
3. **Drain.** In-sample tuned: F +0.016 becomes +0.070 and M +0.052 becomes +0.111 on fresh blocks, adding 0.83 and
   1.21 ms. W2 also relies on S2, which is false for the largest block pairs.
4. **Table, record build and balancing.**
   - The candidate charges F 8.14 and M 10.32 ms.
   - The principal measured pieces at ~39 us/blk and the Mv32 (= K-T record) build at ~30 us/blk, with balancing
     estimated at 15-35 (P10.4). Paired at V6 that is 15.4-19.1 ms.
   - Only P10.4's unbuilt "~5 ns/piece" optimisation (3.7-5.5 ms) matches the F/M charge.
5. **Band records and words.** Charged at 1.45. Measured: 17 us/blk (P10.2), i.e. 3.12 ms.
6. **Refill / band control.**
   - Charged at F 3.85 and M 5.02.
   - Measured for the scalar form (P10.4): literal ~12 + non-literal ~24 us/blk, i.e. 6.61 ms.
   - That figure excludes SIMD lane extraction and insertion.
7. **32-B fallback.** Its rows are not priced. They are triggered by legal wide-run or many-piece blocks; no corpus
   cost.

## Charged budget (`price_check.py` -> `price_check.txt`; x1 pf ms, V6 budget 35.28, replaced 43.33)
| walk (ns / lane-step) | candidate F fixed 14.16 | candidate M fixed 18.52 | measured-optimised 15.1-16.9 | measured-current 26.8-30.5 |
|---|---:|---:|---:|---:|
| 1.33 S1 (one MLP hop, i9p:4961) | 30.68 (+1.57 bars) | 35.69 (0.95) | 32.3-34.1 (1.15-1.38) | 44.0-47.7 (-0.54..-0.08) |
| 1.77 candidate M | 36.15 (0.89) | 41.36 (0.24) | 37.9-39.8 (0.44-0.67) | 49.7-53.4 (<0) |
| 1.99 candidate R | 38.89 (0.55) | 44.20 (-0.11) | 40.8-42.6 (0.09-0.32) | 52.5-56.2 (<0) |
| **2.85 P9.3 realised** | **49.57 (-0.78)** | **55.30 (-1.49)** | **51.9-53.7 (-1.29..-1.06)** | 63.6-67.3 (<0) |

Drain is fresh, matched to the configuration: F +0.070, others +0.111. A cell passes the budget, i.e. saves at
least 1 bar, only when its total is <= 35.28.

**Break-even walk price at V6.**
- Candidate F fixed costs: 1.70 ns. Candidate M fixed costs: 1.30. Measured-optimised: 1.42-1.56. Measured-current:
  0.37-0.65.
- At the stale budget the same cases give 2.06, 1.65, 1.65-1.81 and 0.49-0.80.

**VM paired-ratio check (reject-only).**
- The criterion is candidate VM all-in <= 35.28/43.33 = 0.814 x Open's replaced stages, i.e. <= 192 us/blk at
  Open = 236 us/blk (P10).
- The walk16 form's measured items alone already exceed it: floor 146-149 + pieces 39 + records 17 = 202-205 us/blk
  = 0.856-0.869 x Open. Only the most favourable P10 session (262 us/blk) gives 0.771.
- Adding the lowest estimate of any necessary unmeasured item rejects it: balancing +15 gives 0.92, serial refill
  +34 gives 1.00, and fresh drain gives 0.90.
- The candidate's "does not reject" pairing (50-65 against 48-70, a cross-session min/max) becomes 0.82-1.18 with
  P10's paired Open of 55-61 ms. That projects to 35.5-51.2 ms at V6, which rejects even at the optimistic end.
- K-T itself is unmeasured, so the VM rule cannot clear it either.

**R2 tower and R1 (same script).**
- R2 at V6:
  - Tier B 33.86 passes by 1.42, but only under A1, which is one MLP hop per event.
  - Scalar M 40.07 and R 46.27 fail. So do K-R2 static (36.93) and K-R2 x1.6 (48.45).
  - With events at 2.85 ns, the total is 30.87 before pushes, search and the 7.84 ms of mispredicts. That gives
    43.0, which fails.
  - At the P9 scalar floor2 (paired 6.22 ns) the events alone give 51.25.
- R1: the exposed cost is 7.0 / 12.0 / 14.1 ms at realisation 1.0 / 1.7 / 2.0, against margins of +5.41 (hot) and
  +2.54 (DRAM). The claim stays CONDITIONAL on hiding.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R4/checks/simd-realisation
python3 ktsim.py 3 67 132 186 223 289 357 411 > kt8.jsonl && python3 agg_kt.py kt8.jsonl > kt8_agg.txt   # ~2 s
python3 ktsim.py 54 63 101 216 231 303 415 > kt_pthick7.jsonl                                         # p in thick runs
python3 exact.py captured 3 223 54 63 > exact_cap_a.jsonl; python3 exact.py captured 67 132 186 289 357 411 > exact_cap_b.jsonl
python3 exact.py captured 101 216 231 303 415 > exact_cap_c.jsonl
python3 exact.py synthetic > exact_synth.jsonl                                                          # ~10 s
python3 ../../simd-realisation/split2.py 3 67 132 186 223 289 357 411 > cand_split2_fresh8.txt           # candidate scheduler, fresh blocks
python3 subend.py 3 223 54 357 > subend4.jsonl                                                         # sub-piece margins == original
python3 price_check.py > price_check.txt
```
