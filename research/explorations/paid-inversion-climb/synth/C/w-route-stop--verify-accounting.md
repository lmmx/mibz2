# w-route-stop, verify (accounting and measurement lens)

**Status: COMPLETE. Verdict: STANDS, with corrected numbers.** This is an independent adversarial check of the
route-level STOP W1 `w-route-10gbs-stop` in [w-feed-w-composition.md](w-feed-w-composition.md) (witness
`scripts/w_composition.py`). Lens: accounting and measurement. The work was build-free: Python 3 with numpy on three
immutable evidence bundles (sha256 asserted) and the records cited below. My script imports nothing from the inventor's
witness or from `synth/tools.py`.

**Summary.**
- Every MEASURED number of the claim reproduces from the contended-first-touch bundle, and its stack sums re-add.
- Two measured quantities are misread:
  - #3940's "realisation 0.80" divides a **process-wall** ratio (read + call + verify + exit, base 256.55 ms) by a
    call-level prediction. The call itself fell **10.57 ms** (0.923), so #3940 realised 1.3-1.6x its prediction.
    The c = 0.669 scenario therefore has no support.
  - The "best measured c = 1.051" is one build's paired geometric mean. It is pulled by the base arm's two cold first
    runs (127.9 and 119.4 ms, against a steady 108.9). Robust statistics on both builds give **c = 0.87-0.89**.
- The W2 table carries pre-check values for FJ1, PES-W and E1. Their checks, committed 5-42 minutes before the
  claim's last edit, cut them. The visit oracle uses the stale chase price.
- With the corrections applied in both directions, the bound is tighter, not looser. In model ms x1:

| quantity | claim | corrected |
|---|---|---|
| realistic stack | 39.9 | 31.2-37.7 |
| projected throughput, realistic | 6.7-7.0 GB/s | 6.7-7.2 GB/s |
| ceiling stack, no visit body | 121.7 | 103.3-117.8 |
| c needed at those ceilings | 1.04-1.11 | 1.07-1.38 |

- The binding resource FT + MEM + SHARE stands. E2 caps every composition at 8.24 GB/s unless traffic falls by at
  least 0.73 B/B, and the only priced traffic cut (E1) is now STOPped.

## Claim tested

W1: 10 GB/s (83.9 ms wall for fresh `decode_parallel` on Wikidata x4 at ten workers on the i9, now 135.9 ms) is not
reachable on `10t_direct` at realistic prices; the binding resource is FT + MEM + SHARE. I tested every number the claim
rests on:
- the measured call: 329.4 ms x1 CPU at 135.9 ms wall, and 59.2 ms x1 kernel;
- first touch: 218,452 faults x 5,308 cycles, in-situ first touch 70.2 against 41.34, and the 120.2 fresh-output
  path (37%);
- S = 4.15;
- the requirement 126.1-135.0 and c = 1.051 / 0.836 / 0.669;
- E2: 4.116 B/B against 3.39;
- the stacks 39.9 / 121.7 / 176.0 and the projections 6.7-7.0 / 8.0-9.7 GB/s;
- the 63-subset enumeration;
- the three reopen conditions.

## Witness

```
# from the repository root
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/verify_accounting_route_stop.py
```

It reads, with `git show` and a sha256 check:
- `origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz` (`6239a09c...4f50fed8`), the measured call;
- `origin/evidence:front-ranks/run-20261223T233056Z.tar.gz` (`b9f4af46...8b46194`), #3940 on the i9;
- `origin/evidence:worker-kernel-stack-i9/run-20261219T230725Z.tar.gz` (`ad3175ca...dc4df09`), the 0.5.35 par_fused
  stack, the source of c.

It also reads `research/explorations/synth-operation-holes/results/holes.json` (the direct stages) and
`research/cost-map/results/i9-prices.json` (0.5.33 stage counters). It prints only and runs in about 0.3 s. Constants
taken from records carry their file:line in the script.

## 1. The measured call reproduces (MEASURED, contended-first-touch bundle, cell `insitu-10`)

| quantity | claim | re-derived | note |
|---|---|---|---|
| wall | 135.9 | 135.885 (median of 7 time reps, 134.9-141.3) | count-phase reps: 136.6 |
| CPU | 329.4 ms x1 | 329.38 (task-clock 1317.53 ms x4 / 4, 4.898 GHz) | |
| kernel | 59.2 | 59.19 (`cycles:k`); rusage sys 62.1 | |
| faults | 218,452 | 218,452 | median of 3 reps |
| cycles a fault | 5,308 | 5,308 (ratio of medians); 5,304 (median of per-rep ratios) | all kernel cycles / faults |
| instructions | 2,904 M | 2,904 M, IPC 1.80 | 0.5.33 stage sum 3,114 M (-6.8%) |
| traffic | 4.116 B/B | 4.116 (sum of medians; read 1.803, write 2.313); per rep 4.114 / 4.138 / 4.121 | |
| DRAM rate | 25.39 GB/s | 25.41 (window), 25.48 (per rep) | |
| S | 4.15 | 4.13 (time-phase wall); **4.87** (count reps' own wall) | mixes phases; one phase throughout moves the requirement by +0.8% (127.1) |
| real conversion | 0.4126 | 0.41254 ms wall a real ms x1 | |
| E2 | 101.8 ms, 8.24 GB/s; <= 3.39 B/B | 101.8 ms, 8.24 GB/s; 3.390 (2.88 at 85%) | |
| coupling | 65.0 / 157.7; tax 0.056-0.136 | 64.9 / 158.0; tax 0.056-0.136 | |

## 2. Ledger, first touch and the fresh-output path (PRICED from MEASURED)

**Reproduced.**
- The model total is 345.693 + 6.984 = 352.677, which is 23.29 (6.6%) above the measured call.
- The claim's three corrections give a table of 321.1-328.8, so the call sits **+0.6 to +8.3** above it.
- spell+check 127.829 has a remainder of 51.90.
- The fresh-output path is **120.16**, which is 37.0% of the corrected base 324.9 (36.5% of the measured call).
- Inversion work totals 204.8: front 105.6, construction 55.3, chase and visits 43.9.
- In-situ first touch is **70.20** = 59.19 + 11.01, where 11.01 is 51,196 pages x 1,053 cycles.
- The 0.5.33 finish excess is 69.3 and the Plan excess is 24.8.

**Omitted correction.** The ledger leaves out the wiring correction in vocab/prices.md:148-151: the direct route runs
scalar `wire_fwd_edges_aa` at a measured 20.42 ms x1, not the table's 13.312, which adds +7.11.
- With it, the table is 328.2-335.9 and the call sits **-6.5 to +1.2** against it.
- If P6's 13.9 also holds on direct, the call sits +7.4 to +15.1.
- So "what remains is at most about 22 ms x1" becomes at most about 15. The bound is unaffected.

**The 70.2 label.** The 5,308 cycles a fault is all kernel cycles divided by faults, so the 59.2 includes:
- the 13,666 scratch faults (2.95);
- the unnamed in-situ residual A (12.25, contended-first-touch/readback/extras.txt:16-17).

The output-page first touch is therefore about 44.0 (the matched-pace W=10 micro) + 11.0 = 55.0, which is +13.7 over
41.34 and not +28.9. The claim's "+28.9 matches the planner's 29.2" is a match of totals, not of output first touch.
The C.3 slope through the call's point mixes in the same non-fault kernel time. The claim credits none of it, so the
bound is unaffected.

## 3. #3940 on the i9: a process-wall ratio read as a call ratio (MEASURED, front-ranks bundle)

The scorer's 0.9597 [0.9521, 0.9673] is on base 256.55 ms. It is `wall`, the child process from spawn to exit:
- schema `ab-child/2`;
- each row carries `read_s` 16.6, `api_s` 137.7 and `verify_s` 59.3 ms, and about 43 ms of exit;
- I reproduce 0.9597 as the paired geometric mean of `wall`.

The call is `api_s`:

| build, corpus | field | base | candidate | diff | ratio of medians | paired median | paired geomean |
|---|---|---:|---:|---:|---:|---:|---:|
| default, x4 | process `wall` | 256.55 | 247.55 | -9.00 | 0.9649 | 0.9615 | **0.9597** (scorer) |
| default, x4 | call `api_s` | 137.73 | 127.16 | **-10.57** | **0.9233** | 0.9207 | 0.9307 |
| default, x4 | CPU (ms x4) | 1443.90 | 1342.25 | -101.65 | 0.9296 | 0.9273 | 0.9345 |
| jcc32, x4 | call `api_s` | 138.95 | 130.03 | -8.92 | 0.9358 | 0.9276 | 0.9232 |
| default, distinct | call `api_s` | 1167.03 | 1152.11 | -14.91 | 0.9872 | 0.9862 | 0.9873 |

**What the call measured.**
- It saved **10.57 ms wall** (9.54-10.93 across statistics), or 7.7% of the call.
- CPU fell by 25.41 ms x1. That gives 0.416 ms of wall per CPU ms, which matches the throughput conversion 0.4125.
  The saving is real and consistent.

**Realisation against the planner.**
- Run K (map/prices.md:387) predicted 0.9500, which is -7.34 ms of model wall.
- Measured against that, the realisation is **1.44** against -7.34 and **1.53** against 5% of the measured base. The
  range is 1.30-1.59.
- Against run K's naive pre-overlap stage deltas (21.09 ms x1, close to the checked est 21.0) it is 1.20-1.28 in wall
  and 1.21 in CPU.
- The claim's 0.80 [0.66, 0.96] (lines 122-124) is (1 - 0.960) / (1 - 0.95). That divides a process ratio by a call
  ratio.

**Consequences.**
- The c = 0.669 row (line 139) is withdrawn. So is its "no subset reaches the requirement" (line 194).
- "#3940 alone measured 5.44 ms wall (about 14 model ms)" (line 296) should read **10.6 ms wall = 27.4 model / 25.6
  real ms x1**, which is 2.6x the bar.
- The same misread sits in synth/CAL/VERDICT.md:21-22 and vocab/prices.md:160-161 ("14.1 realised, 0.67x"). The
  correct figure is 1.1-1.35x of 21.0.
- map/prices.md:441 ("about 1.25x overstated on x4") makes the same misread: #3940 is understated by about 1.4-1.5x.
- On distinct, the call dominates the process, so the process ratio (0.9870) equals the call ratio (0.9872) and there
  is no misread.

The front-ranks bundle has no IMC group, so #3940's traffic effect is UNKNOWN.

## 4. The composition factor c (MEASURED, bench-worker-kernel-stack-i9, cell `10t_par_fused`)

c = 1.051 is (1 - 0.9135) / (1 - 0.9177), from the report's paired geometric mean for the default build.

**Why that statistic is skewed.**
- In rounds 0 and 1, `pf_base` ran first (order position 0) at **127.9 and 119.4 ms**. Its other ten runs sit at
  108.2-110.8.
- Other arms have single slow runs too (r7a 118.3, v6b 125.9, v6b_p6 127.0). Those move only their own ratio, but the
  base is the shared denominator of every pair.
- So those two base runs lift every arm's geometric-mean saving by about 1.5-2 points.
- The four-arm sum (13.89%) counts that lift four times and the stack (8.65%) only once. This produces both the
  "individual arms realised 1.39-2.23x" and the "~38% sub-additive" (0.623) of map/prices.md:442 and the claim's C.2.

| build | statistic | stack ratio | c against the registered sum | stack against the sum of the four measured arms |
|---|---|---:|---:|---:|
| default | report (paired geomean) | 0.9135 | **1.051** | 0.623 |
| default | paired median | 0.9273 | 0.883 | 0.926 |
| default | ratio of medians | 0.9282 | 0.872 | 0.930 |
| jcc32 | report (paired geomean) | 0.9369 | **0.830** | 1.016 |
| jcc32 | paired median | 0.9320 | 0.894 | 1.106 |
| jcc32 | ratio of medians | 0.9334 | 0.876 | 1.149 |

- The robust c is **0.87-0.89, central 0.880**.
- Under robust statistics, single arms realise 0.52-1.42x their registered savings on default (0.28-1.83x on jcc32),
  and the stack is roughly additive over its measured arms (0.93 on default, 1.11-1.15 on jcc32).
- The bench is par_fused with non-fresh output: median 9,953 minor faults and 88 MB RSS a run, against 218,452 faults
  in the fresh direct call. Its transfer to the fresh direct route is UNKNOWN, as the claim says.
- #3940's 1.3-1.6x is a single body's realisation, not a stack factor. Its stand-in "direct c" would be 1.16-1.33
  (1.39-1.59 x 0.836).

## 5. Requirement (PRICED from MEASURED)

10 GB/s is 83.88 ms, so **52.00 ms of wall** must go. In realised CPU that is:
- **126.1** real ms x1 if S is proportional;
- 130.0 if S is fixed;
- **135.0** model ms x1 at the anchor (0.38530).

All of this is unchanged from the claim. The "real conversion" column divides a real-ms requirement by model-ms body
prices. That treats a model ms as a real ms, which is the end most favourable to the route; it is kept as a bracket.

| c | priced savings needed, all bodies (real / S fixed / anchor) | from the other bodies after #3940's measured 10.57 ms |
|---|---|---|
| 1.051 (report statistic, default; upper reading) | 119.9 / 123.7 / 128.4 | 95.6 / 98.6 / 102.3 |
| **0.880 (robust measured, both builds)** | 143.3 / 147.8 / 153.5 | 114.2 / 117.8 / 122.3 |
| 0.836 (planner, 1 - alpha) | 150.8 / 155.5 / 161.5 | 120.1 / 123.9 / 128.6 |
| ~~0.669~~ (withdrawn, section 3) | ~~188.5 / 201.8~~ | - |

## 6. Stack values: stale prices and double counts

The claim's last edit was committed at 18:17:07. Each check below was committed before it.

| body (family) | claim realistic / ceiling | corrected realistic / ceiling | source | direction |
|---|---|---|---|---|
| #3940 (front) | 17.63 / 25.48 | measured 10.57 ms wall (T1), or 17.63 / 25.48-27.21 in the stack (T2) | section 3; measured CPU saving 25.41 real = 27.21 model | loosens |
| FJ1 (front) | 1.70 / 23.40 | **0.7 / 11.1** [2.6, 16.4]; -8.4 as stated | INV1/front-joint--1--check.md:10-14 (17:35:35); inexact for blocks with symbol 256 | tightens |
| PES-W, mispredict family (construction) | 1.81 / 6.28 | **0** (-1.5, range -0.9 to -6.4) / 6.28 (family oracle 8.69 x 0.723) | INV1/induction--1--check.md:15-19 (18:10:17); stated TailWindow rule refuted | tightens |
| E1 EvictOutput (output memory) | 5.98 / 17.99 | **<= 0** (-4.1 under the stack) / **11.9** (7.3 with wiring dropped) | b-seed-sys-output-l3-evict--1--check.md:9-13, 265-267 (18:12:19), STOP. Base is the CPI-type excess 19.07 (check 19.13), not the whole route excess 25.96 | tightens |
| visit free oracle | 0 / 54.28 | 0 / **42.85**; 38.1 net of E1's chase term | vocab/prices.md:97-98: 2.6 ns uses the stale chase 1.605; the claim's own A.3 (line 85) cites 2.17. E1's chase excess is not recoverable once every visit is removed | tightens |
| aa-interval (construction) | 2.62 / 6.22 | 2.62-**6.22** / 6.22-**17.25** | W00/seed-seed-words.md:184-202: 3.2 is at the paper wire. 7.6 is the pick's realistic in real terms (scalar wire 20.42), not a ceiling. Its floor (lb 10.1) gives (10.766 + 20.42 - 10.1) x 0.818. Unchecked; overlaps E1's wiring term (dropped in the high case) | loosens |
| Huffman family (front) | 0 / 2.70 | 0-**2.9** / 2.70-**9.0** | INV1/huffman.md:143-145, 169: the cell offers ~4.4 realistic including magic ~1.5; its optimistic ceiling sum is 11.6, or 9.0 without magic | loosens |
| unchanged: MTF 1.88 / 6.40, magic 0 / 3.60, fold+PPL 6.28 / 14.36, P0 1.57 / 3.04, rope 0.49 / 4.84, scheduling 0 / 2.5, CRC 0 / 4.9 | | | the STOPped families stay in as ceilings, which flatters the route | - |

Net change:
- Realistic, excluding #3940: 22.3 -> 13.5-20.0.
- Ceilings without visits, excluding #3940: 96.2 -> 77.9-90.5.
- Ceilings with the visit oracle: 150.5 -> 115.9-128.6.

## 7. Corrected stacks, projections and the enumeration (PRICED)

The script reproduces the claim's own values:
- sums 39.9 / 121.7 / 176.0;
- c needed 3.16-3.38 / 1.04-1.11 / 0.72-0.77;
- minimum sets front + output-memory + visits at c = 1.051, construction + front + output-memory + visits at 0.836,
  and none at 0.669;
- the visit body needed: 80.0-88.5 with the others realistic, and 6.7 with the others at ceiling at the anchor
  (-1.8 at the real conversion).

**The claim omits its own most favourable projection.** The W2 projections ("ceilings 86.6 / 96.7 / 104.5 ms",
"8.0-9.7 GB/s") use only the anchor. At the real conversion, which the claim calls "the more favourable to the route"
(line 27), its own 121.7 at its own best c = 1.051 gives **83.1 ms = 10.09 GB/s**. By the claim's numbers, reopen
condition (b) was therefore met by its own best measured c. Its ceiling-case STOP rested on c < 1.04 for a direct
stack, which is UNKNOWN. The corrections below remove that.

**Treatments.**
- T1 credits #3940's measured call saving and multiplies only the other bodies by c.
- T2 keeps #3940 at its planner value inside the stack, which is the claim's convention.

The GB/s ranges below run from the anchor on the low sum to the real conversion on the high sum.

| stack | T2 sum | c needed T2 / T1 | GB/s at c 1.051 | GB/s at c 0.880 | GB/s at c 0.836 |
|---|---:|---|---|---|---|
| realistic | 31.2-37.7 | **3.35-4.33** / 5.01-7.95 | 6.80-7.02 (T1 7.00-7.19) | 6.69-6.86 | 6.67-6.83 |
| every non-visit family at its ceiling | 103.3-117.8 | **1.07-1.31** / 1.11-1.38 | 8.92-9.89 (T1 8.94-9.75) | 8.32-9.00 | 8.18-8.80 |
| plus the corrected visit oracle | 141.4-155.8 | 0.81-0.95 / 0.78-0.93 | 10.67-12.28 | 9.54-10.57 | 9.29-10.21 |

- **E2 caps every row at 8.24 GB/s** unless traffic falls by at least 0.73 B/B. The only priced traffic cut (E1) is
  STOPped. Its traffic model also failed its one out-of-sample cell: the 8-thread cell's induced traffic rose to
  1,698.0 KB a block, from 1,282.2, where the model predicted 421.4 / 380.0 (check lines 167-172).
- **The visit body needed (T2; T1 in brackets):**
  - at c = 1.051: 82.3-97.3 [75.5-88.8] ms x1 net with the others realistic, and 2.2-25.1 [5.0-24.5] with the others
    at ceiling;
  - at c = 0.880: 105.7-122.3 [94.2-108.7] and 25.6-50.1 [23.7-44.4];
  - at c = 0.836: 113.1-130.3 [100.1-115.1] and 33.0-58.1 [29.6-50.8].

  The corrected free oracle of removing every visit is 42.9 (38.1 net).
- **Enumeration.** There are 63 non-empty subsets of the six families. Only **32** contain output-memory; the claim's
  line 188 says "the 63 family subsets that contain the mandatory traffic cut". The minimum sets are unaffected.
  - Corrected T2 at c = 1.051: construction + front + output-memory + visits, at all ceilings.
  - At c = 0.880 and 0.836 nothing reaches with the low ceilings.
  - With the high ceilings it takes construction + front + output-memory + visits (c = 0.880, real conversion), and up
    to all six families. At the anchor with c = 0.836 nothing reaches (union 155.8 against 161.5).

## 8. Errors found, ranked by effect on the bound

1. **#3940's realisation is a misread (MEASURED).** A process-wall ratio was used as a call ratio. The corrected value
   is 1.30-1.59, not 0.80, and #3940 alone saved 10.57 ms, not 5.44. Withdraw c = 0.669. This loosens only the
   claim's pessimistic end.
2. **c = 1.051 is a non-robust reading (MEASURED).** It is skewed by two cold base runs. The robust value is 0.87-0.89
   on both builds, and the jcc32 report statistic is 0.830. This tightens.
3. **Stale pre-check values in W2.** FJ1 ceiling 23.4 -> 11.1; PES-W realistic 1.81 -> 0; E1 5.98 / 17.99 -> <= 0 /
   11.9. Realistic falls by 8.8 and ceilings by 18.4. This tightens.
4. **The visit oracle uses the stale chase price,** and E1's chase term is double counted with it: 54.3 -> 42.9
   (38.1 net). This tightens.
5. **aa-interval is priced at the paper wire,** and its ceiling understates its floor: up to +3.6 realistic and +11.0
   ceiling, partly offset by dropping E1's wiring term. This loosens.
6. **The Huffman family is under-credited** against its cell: up to +2.9 realistic and +6.3 ceiling. This loosens.
7. **Ceiling projections are reported at the anchor only.** At the real conversion, the claim's own ceiling stack
   reaches 10.09 GB/s at its own best c. Reporting error; the corrected stack does not reach.
8. **Subset count wording:** 32 subsets contain output-memory, not 63. No effect.
9. **The ledger omits the wiring correction** (+7.11): the residual is at most about 15, not about 22. No effect.
10. **The 70.2 first touch includes non-output kernel time** (scratch faults 2.95, residual A 12.25). The output-page
    excess is +13.7, not +28.9. Not credited, so no effect.
11. **S mixes the time phase with the count phase:** 4.13 against 4.87 within one phase; the requirement moves by under 1%.

Not checked: the held-out section F. The front-ranks bundle's whole-distinct call runs at 2.29 GB/s (1,167 ms for
2,671,200,000 B). That corpus includes non-Open blocks (927 Open of 1,200 in distinct-1200, map/harness.md:62), so it
is not comparable with the Open-block projection of 4.5-4.7 GB/s. UNKNOWN; if anything it tightens.

## 9. Corrected requirement and reopen conditions

**Requirement.**
- Remove 52.0 ms of wall, which is 126.1-135.0 ms x1 realised.
- Priced savings needed are **119.9-128.4 at c = 1.051, 143.3-153.5 at the robust measured c = 0.880, and
  150.8-161.5 at c = 0.836**. The 0.669 row (188.5-201.9) is withdrawn.
- Equivalently, after #3940's measured 10.57 ms, the other bodies must supply 95.6-102.3 / 114.2-122.3 / 120.1-128.6
  priced.
- Side constraint E2: traffic must be at most 3.39 B/B, a cut of at least 0.73, or the ten-worker DRAM rate must exceed
  41.2 GB/s. The highest rate seen is 33.9 GB/s; the fresh and populated W=10 micros both saturate at 32.1-32.6
  (extras.txt:28-29).

**What would reopen it.**
- (a) A visit-structure body worth at least **75.5-97.3** ms x1 net at realistic incumbents at c = 1.051, 94-122 at
  0.880, or 100-130 at 0.836. That is two to three times the corrected free oracle of deleting every visit (42.9; 38.1
  net), against the claim's "at least 80, beyond 54.3-69.1".
- (b) A measured direct-route stack with **c >= 1.07-1.38** and every non-visit family at its corrected ceiling. The
  claim says 1.04-1.11; the robust measured c is 0.87-0.89.
- (c) The reuse lane, which is unchanged: an owner/API decision.

Any of the three also needs a traffic cut of at least 0.73 B/B (E2), and no checked body provides one.

## 10. UNKNOWN terms and whether they could move the verdict

| UNKNOWN | what it would take to move the realistic STOP | plausible? |
|---|---|---|
| c on a fresh direct stack | c >= 3.35 (T2) or 5.0 (T1). The measured stack c is 0.83-1.05 (report statistic) or 0.87-0.89 (robust); single bodies realise 0.3-2.2x | no |
| sustainable DRAM rate above 33.9 GB/s | affects E2 only; the CPU side alone projects 6.7-7.2 GB/s | does not reach the conclusion |
| unchecked bodies (fold+PPL, P0, rope, aa-interval, Huffman builder) | bounded by their ceilings, which are already in the ceiling sums | no |
| #3940's traffic effect (no IMC in its bundle) | irrelevant to the CPU-side bound | no |
| a new visit-structure body | at least 75 ms x1 net at realistic incumbents, two to three times the free oracle of deleting every visit | no |

No UNKNOWN binding term could plausibly move the realistic-price conclusion, so the weakened default does not apply.

## Verdict

**STANDS.** 10 GB/s on `10t_direct` for fresh x4 output at ten workers is not reachable at realistic prices. The
binding resource is FT + MEM + SHARE:
- the 120.2 ms x1 fresh-output path is untouched;
- E2 caps the route at 8.24 GB/s without a traffic cut, and none is checked.

The bound is wider after correction:
- c needed at realistic prices is 3.35-7.95, against the claim's 3.16-3.38;
- c needed with every non-visit family at its ceiling is 1.07-1.38, against 1.04-1.11;
- the measured stack factor is 0.87-0.89 robustly, against the claim's 1.051.

The claim's supporting numbers need replacing as follows:
- withdraw c = 0.669 and the "0.80 realisation";
- state c as 0.88 robust (1.051 as a non-robust upper reading);
- use the checked values for FJ1, PES-W and E1, and the 2.17-ns visit oracle;
- state the corrected reopen thresholds of section 9.
