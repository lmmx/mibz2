# R6 check: mtf-window (independent adversarial check)

Status: FINAL (2026-12-24). Verdict: **STOP upheld; IMPOSSIBILITY upheld only in a narrower reading; the
cost-bound table (CA-W) is unsound in the candidate's declared model and must be rescoped.**
Scripts/outputs: rounds/R6/checks/mtf-window/ (past_share.py, past_share.jsonl). Fresh blocks 13, 29 (fit),
221, 251 (held-out); none used by the candidate.

## What was checked

1. **Law A (rank = distinct bytes since previous same-byte run; first occurrence = seen + unseen-in-use below c).**
   The candidate's checker (mw_counts.py mtf_law_check) skips first occurrences and only the first 20,000 runs.
   Re-checked on all runs of 4 fresh blocks *including first occurrences*: 215,111 runs, 0 mismatches. Holds.
   Consequence (ranks add no information beyond per-byte last-occurrence state) is sound.
2. **Fooling-pair theorem.** Read mw_fool.py: swap law asserted (LF changes in exactly the 2 swapped entries);
   cycle count 2 after swap 1, 1 after repair; byte counts equal; `L1[:cut+1] == L3[:cut+1]` with
   cut = start of run k+W+1, so run k+W's end is fixed and every record and rank through run k+W agree;
   p untouched; inverted partner passes the RLE1 parse. Construction is valid and the 33 instances are
   genuine. Sound *as stated*: no machine in M_W decides literal / band start / PIDX / C-thin correctly on
   *every* valid block at record k+W, for the tested W.
3. **Cost bound (CA-W table, 0.41 ms at W<=64, 4.20 at W<=1024).** NOT sound in the declared scope.

## Defect: the share metric does not match model M_W

M_W gives the machine *unrestricted state over records 0..k+W*. Then any decision whose deciding content lies in
the **past** (signed distance <= 0) is decidable at W = 0. The theorem only shows that not *every* instance is
decidable; a partial decider ("decide when the content is already seen, defer otherwise") is not excluded. But
mw_price.py multiplies stage prices by the **symmetric** share |dep| <= W, which counts only the window.

Signed shares (past_share.jsonl, 4 fresh blocks):

| block | LIT past | LIT dep<=64 | LIT dep<=1024 | PIDX past | PIDX dep<=1024 |
|---|---:|---:|---:|---:|---:|
| 13 (fit) | 47.5% | 47.8% | 51.1% | 45.1% | 50.4% |
| 29 (fit) | 46.4% | 46.6% | 50.5% | 45.9% | 53.4% |
| 221 (held) | 47.2% | 47.4% | 50.7% | 46.4% | 51.9% |
| 251 (held) | 47.2% | 47.5% | 51.3% | 46.9% | 52.5% |

(Candidate's 8 blocks agree: future share LIT 53.15%, PIDX 54.06%.) Re-running the candidate's own CA-W
arithmetic with the M_W-decidable share at W = 0: literal 15.27 x 0.471 = 7.19 ms + arena 8.82 x 0.461 = 4.06 ms
+ cuts 0.235 = **11.5 ms, above the 8.05 bar**, before any elimination/seal/wiring share. So "removable <= 0.41 ms
at W <= 64" is false for M_W with free evaluation. It holds only for a *bounded-state* machine (window plus
per-byte counters), which is not what the file claims ("any online Pass-1 machine ... unrestricted state").

## Why the STOP nevertheless stands (changed argument)

Free evaluation is the wrong allowance in either direction. Literal(x) is in fact known for **all** x at W = 0 in
F coordinates: at L-row y Pass 1 knows LF(y) (W=0 counter) and R[y], so it can set flag[LF(y)] = R[y]; a run maps
to a contiguous F range. After Pass 1 the full literal bitmap (and PIDX via strip images) exists. R1
literal-streaks priced exactly this knowledge (validity bitmap 0.03..1.35 ms x1) and the best exploitation still
nets only +4.91 ms (< 8.05; family ceiling 51.8-55.4 < 69.74). Arena work movable into Pass 1 = 0 (R3
pass1-without-arena); construction >= 1,831,217 compositions (R4 model M). So knowledge is not the binding
constraint at any W; exploitation is, and every exploitation route is already STOPped. MTF ranks (Law A) add
nothing to any of these. The correct STOP reason is "reduces to R1 literal-streaks / R3 / R4 STOPs", not the
CA-W window table.

## Corrected statements for the principal

- Keep: Law A; W = 0 table (f_s, I-rank, R, D, mark, rA_id class, bucket cuts) = Open Pass 1 already; rank
  carry 0.20..2.02 ms buys nothing; fooling-pair construction (reusable) proves no *total* D-side online rule.
- Rescope: the theorem rules out total deciders only; ~47% of LIT and ~46% of PIDX decisions are decidable
  online from the prefix. The CA-W window table bounds only bounded-state machines.
- Transferable result 4 ("needs a deferred F-side write, not a window") is the correct one and should be the
  headline: the information is available at W = 0 in F coordinates for all rows.
