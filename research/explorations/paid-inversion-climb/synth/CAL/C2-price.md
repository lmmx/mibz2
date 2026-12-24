# C2: blind price for Syms->Strips+ThinQ (the MTF/RLE2 front writes the Pass 1 outputs directly)

Status: COMPLETE. Verdict: **promising**, at the finalist line. lb 23.6 ms, est 45.4 ms (range 36.0 to 56.0),
bookkeeping 0.64 ms, against a budget of 56.49 ms x1. Build-free (Python and numpy, objdump of an existing
binary). Priced blind: I read no outcome records (no frontier/, docs/journal, docs/site, INV/map/,
INV/LEDGER.md, INV/rounds/, INV/synth/W*/, INV/synth/CAL/C1-price.md, other explorations, git log or PR
text). Per the role, this file is not committed.

Root: `Syms -> Strips + ThinQ` (`T.hole`: budget_direct 56.49, budget_pf 57.63, minimal, possible). Units:
x1 CPU ms over the 233 Open Wikidata blocks, 10t_direct, 0.5.35. The shipped cost of the replaced stages is
mtf 32.537 + pass1 34.534 = 67.071 ms, so a body saves the 10.58 ms bar only if it costs at most 56.49 ms in
total. The finalist rule (README step 8) also needs a reviewed estimate of at most 0.8 x 56.49 = 45.19 ms.

## 1. The body as priced

One loop per block replaces `runs::front_compact` (front_avx2_u8) followed by `OpenCells::try_program`'s
admission and `construct_first_slot8`. The literal loop of the shipped front is kept (bitmap pass,
tzcnt/blsr literal walk, vpshufb MTF, RUNA/RUNB length). At the point where the front now stores a u16 record
(`byte<<8 | len`, cut at 127) and does `cnt[c] += total`, the fused loop instead does the following.

- **Thin run** (total w <= 16): load `Slot8.cur` for byte a, compute `next = cur + 2w`, test `next > end`
  (a chunk is full, so `push_slow` runs), store the 32-byte rank vector V at cur, store next. Then
  `V += WTAB[w]`, where V holds u16 lanes pos..pos+15 and WTAB is a stack table of broadcast w, and
  `pos += w`. This is 8 fused-domain slots, counting the indexed `vpaddw` as un-laminated, plus about one
  spill slot. m (retained rows) is not maintained per run: wherever it is needed (chunk ends, the mark, the
  end of the block) it is derived as pos - T, where T counts thick rows.
- **Thick run** (w > 16): an inlined cold block (`thin_of`, the p-split test, `push_strip` with its bound,
  thick[a] / thick_rows[a] / ns / T, V and pos update, re-evaluation of the event flag, and the admission
  record count `ceil(w/127) - 1`). This is about 48 slots. No 127 split and no continuation merge happen,
  because the front never cuts the run.
- **Events** (primary row p, 65,536-row epoch cuts, block length limit): these are hoisted per 64-symbol
  bitmap word. If every literal in a word is thin, the word advances pos by at most 64 x 16 = 1024 rows. So
  at each word start the loop tests `pos + 1024 > E`, with E = min(p, next epoch, limit), and selects the
  fast or the slow word loop. A thick run re-tests the flag after it moves pos. The shipped 256-record batch
  hoisting relies on records being cut at 127 (a batch covers at most 32,512 rows); the fused loop has no
  such bound, so it must use this per-word device instead.
- **Admission is decided afterwards.** The pass runs with the bounds of `Cap::NONE`. At block end it computes
  records = literals + sum(ceil(w/127) - 1), n = pos, `Cap::cap(records, n, p)`, `lazy_counts_admit(records, n)`
  (which needs only records and n, as cells_lazy.rs:28 shows), and the dense-band tests `m > cap.m || ns > cap.strips`.
  It also checks `ptr < n` and that `seq_to_unseq` is distinct on the reachable entries (O(256), replacing
  the O(records) `records_injective`).
- **Fallback:** on any refusal, the fused state is discarded and the shipped path re-runs from `b.syms`,
  which the fused pass leaves intact: `front_compact`, then `invert_and_unrle_runs` and the rest
  (placed/contiguous.rs:145-190).

### Exactness (PROVED by an informal refinement argument from the cited source; not machine-checked)
1. `records_injective` (open.rs, doc comment) holds whenever the `seq_to_unseq` entries that the symbols
   reach are distinct. In that case the front's records are exactly the maximal runs of L, with runs over
   127 cut into 127-records. `take_thick` merges these back (`width == 127` loop) before any strip or mark
   work. So the shipped Pass 1 performs, in L order, one take per maximal run with arguments (a, pos, w).
   The fused loop performs the same takes in the same order with the same arguments, because it has the
   maximal runs before any cut. Every state transition (Slot8 cursors, `push_slow` chunk order, epoch cuts,
   `thin_of`, `push_strip` fields, mark and mark_byte) is therefore identical, and so are ThinQ and Strips.
   The batch hoisting is only an optimisation: the NO_MARK and NO_EPOCH variants compute the same
   transitions.
2. Admission is equivalent. `OutQMeta`'s limit is a sticky refusal bound (outq.rs:92, 244, 499), and
   m and ns only grow. So "the capped pass is refused" equals "the final m > cap.m or ns > cap.strips".
   The within_cap pre-pass and `Cap::cap` are functions of the records, n and p, which the fused pass knows
   exactly at its end.
3. Malformed input: a front error aborts the fused pass and returns the same `None`. A non-injective
   alphabet or any refusal takes the shipped path from the intact syms, so the output and the error class
   are unchanged.
4. Nothing on the success path reads `s.runs` or `cnt` after `try_program` returns Some
   (placed/contiguous.rs:154-163), so dropping the records and counts is safe.

## 2. Counts (x1; PRICED: captures scaled by block-costs.tsv, see Replay)
| quantity | x1 |
|---|---|
| front records (cut at 127) | 16,320,934 (exact) |
| maximal runs = literals | 15,134,750 |
| thin runs (<= 16) | 14,379,729 |
| thick runs (= strips; p splits add at most 233) | 755,021 |
| runs > 127 rows | 171,451 |
| continuation records | 1,186,184 |
| 64-symbol bitmap words | 390,401 |
| retained rows m | 26,567,581 |

Fit residuals: continuation records = 0.00776(n - m) - 0.311 strips, with a maximum relative error of 2.5%
over the 16 captures. Strips and m were reproduced exactly from the capture arrays.

## 3. Shipped anatomy (disassembly of the prebuilt base arm, pin 10ffe9de; callgrind.md for counts)
- front_avx2_u8, fast literal (MTF index < 33, 98.6% of literals): 25 instructions, of which the emission
  is 4 (2 byte stores, pointer add, `cnt[c]` RMW: about 5 slots). Runs over 127 take a split loop
  (about 35 + 7 instructions per record). The model reproduces b1 front Ir 1,432k against callgrind's 1,449k.
- process_chunk_slot8_avx2 thin record: 19 instructions, about 17 slots, about 4.25 cycles (record load,
  w/a decode, loop control, vmovd + vpbroadcastw + vpaddw, two stores).
- take_thick: outlined, with 12-argument marshalling. About 102 instructions per thick run plus 13 per
  merged continuation record, with about 34 more instructions of call-site and reload work.
- Stage counters (10t_direct, /4): front 9.79 cycles, 26.2 instructions and 0.0665 mispredicts per record,
  74.9% retiring. Pass 1: 10.38 cycles, 26.4 instructions and 0.083 mispredicts per record, 60.1% retiring.
- A bottom-up model of the shipped Pass 1 explains 29.2 of its 34.5 ms: thin loop 12.45, thick work 8.56,
  other 3.21 (records_injective, the within_cap pre-pass on 5 dense blocks, chunks, epochs, per-block work,
  out zeroing) and mispredicts 4.96 (1.358M x 3.65 ns). That leaves a residual R = 5.36 ms, which I take
  to be mostly memory stalls (the stores into chunk lines and the record stream).

## 4. Itemised charged cost (x1 ms; clock 4.91 GHz; r = marginal cycles per slot)
| item | count x1 | unit price | central | low | high | class |
|---|---|---|---|---|---|---|
| F1 kept front decode: shipped mtf 32.537, less emission (5 slots x r_rem on non-long literals: 4.60) and the 127 split path (85 instr / 3 IPC + 2 mispredicts per long run: 2.23) | 15.13M literals | 1.70 ns | 25.73 | 24.81 | 26.49 | PRICED |
| F2a thin push in the front: 8 slots x r_add | 14.38M | 0.49 ns | 7.03 | 4.39 (6 slots, r 0.25) | 10.54 (10, r 0.36) | PRICED |
| F2b fusion register spill (front already holds 14 GPRs + rbp; rsi is freed by the removed record pointer) | 15.13M | 0.06 ns | 0.93 | 0 | 2.22 (2 slots) | PRICED |
| F3 thin/thick mispredicts (k = 1.47 per thick run, as in shipped Pass 1, which also includes merge-loop exits that vanish here: conservative) | 1.11M | 3.65 ns | 4.05 | 2.76 (k 1.0) | 4.41 (k 1.6) | PRICED |
| F4 inlined thick cold block, about 48 slots, about 19 cycles | 0.755M | 3.87 ns | 2.92 | 2.15 (14 cyc) | 4.46 (29 cyc) | PRICED |
| F5 chunk takes, `push_slow`, epoch cuts (same work as shipped) | about 49k chunks | | 1.00 | 0.90 | 1.30 | PRICED |
| F6 per-block Pass 1 state init, all_thin, post hoc admission, O(256) injectivity | 233 | 2000 cyc | 0.10 | 0.10 | 0.10 | PRICED |
| F7 `out` zeroing (atlas 0.045 ns/B, 11.5 MB) | 11.5 MB | 0.045 ns/B | 0.52 | 0.52 | 0.52 | PRICED |
| F8a event flags per word (6 slots) plus a slow word loop on about 2% of literals (4 slots) | 0.39M words | | 0.22 | 0.18 | 0.26 | PRICED |
| F8b admission record count (2 slots per word, 5 per thick run) | | | 0.28 | 0.23 | 0.33 | PRICED |
| R share of the shipped Pass 1 residual that survives (queue-line stores stay, the record stream goes) | 5.36 ms | 0 / 50 / 100% | 2.68 | 0 | 5.36 | UNKNOWN |
| fallback re-run (all 233 blocks admitted: 198 outright, 30 lazy, 5 within_cap) | 0 refusals | front + shipped route per refusal | 0 | 0 | 0 | PRICED |
| **total** | | | **45.44** | **36.04** | **55.99** | |

Cross-check with a slot-throughput model: shipped front slots, less removed slots, plus added slots (559M
slots in total), at the front's measured 3.0 slots per cycle, plus the net added mispredicts and the fixed
terms gives **44.8 ms**. At Pass 1's 2.4 slots per cycle, with R set to 0 because Pass 1's stalls are
already in that rate, it gives **51.6 ms**. Where the 21.6 ms central saving comes from: emission 4.60,
split path 2.23, Pass 1 thin loop 12.45 -> 7.95 (4.50), thick work 8.56 -> 2.92 (5.64), mispredicts 0.91,
other 1.10, residual 2.68.

## 5. Lower bound (PRICED; unavoidable terms only; mispredicts excluded as avoidable in principle)
| term | ms |
|---|---|
| L1 front decode: measured, less the emission slots at the 4-wide floor, less 2.6 cycles of stall per literal (more than all of the front's FE + BE stall), less the split path | 18.56 |
| L2 thin push: 6 slots (cursor load, next, full test, vector store, cursor store, V update) at 0.25 cycles | 4.39 |
| L3 thick: 16 slots at 0.25 cycles | 0.62 |
| L4 chunk takes: 30 slots each | 0.08 |
| **lb** | **23.65** |

The pure 4-wide slot floor of the whole body is 19.6 ms. Both bounds are far below 56.49, so the body cannot
be pruned on its lower bound.

## 6. State bookkeeping (the state that keeps the result exact, and where it is charged)
| state | produced and consumed | charged in | ms |
|---|---|---|---|
| per-word event flag (p, epoch, limit) and the slow word loop, which replace the batch hoisting that relied on the 127 cut | every word; slow loop on about 2% of literals | F8a | 0.22 |
| thick-run re-test of the event flag | every thick run | inside F4 (3 slots) | 0.14 |
| admission record count `ceil(w/127) - 1` (`Cap::cap` and `lazy_counts_admit` need the shipped record count) | every word and every thick run | F8b | 0.28 |
| post hoc cap, `ptr < n`, injectivity, and the m = pos - T derivation | per block, per chunk end, at the mark | F6 / F5 | about 0.01 |
| fallback detection: sticky `over`, front errors, refusal, then re-run from syms | per block; re-run cost 0 on this corpus | F6 | 0 here |
| **bookkeeping_ms** | | | **0.64** |

This state replaces the shipped versions rather than adding to them. The fused body removes the 32.6 MB
record buffer (written and read again), the `cnt` RMW, the 127 split and merge, `records_injective`'s
O(records) pass, the within_cap pre-pass and the 12-argument thick call. It adds no per-visit rank log, no
scatter and no neighbour or partner probe. Each subset saving is credited only after charging the test that
identifies it on the whole set. The `> 16` test replaces the front's `> 127` test on every literal, and its
mispredicts are charged on every thick run (F3) rather than only on the long runs whose split path is
removed.

## 7. Per-unit work against the shipped kernels (instruction model calibrated on callgrind b1/b51/b379)
| block | shipped front + P1 Ir per visit (callgrind) | fused (model) | Ir ratio | Bcm per visit shipped / fused |
|---|---|---|---|---|
| x1-b1 | 33.7 | 22.3 | 0.66 | 0.115 / 0.091 (0.79) |
| x1-b51 | 31.1 | 21.6 | 0.69 | 0.070 / 0.056 (0.80) |
| x1-b379 | 29.4 | 20.3 | 0.69 | 0.082 / 0.068 (0.84) |

A thin literal costs about 31.5 instructions instead of 25 + 19 = 44 (0.72). Mispredicts fall from 2.44M to
about 1.85M x1 (0.76). The time ratio in the central case is 45.4 / 67.1 = 0.68. The justification is that
the body removes record encoding (4 instructions), record decoding and loop control in Pass 1 (about
6 instructions), the call marshalling (about 34 per thick run) and the merge (13 per continuation record),
and adds about 9.5 per thin run, 48 per thick run and 8 per word. The shipped P1 model is 8 to 11% below
callgrind. If that unexplained share survives, the ratio rises to about 0.72 to 0.75.

## 8. What is PROVED, PRICED and UNKNOWN
- PROVED (informal, source-cited): exactness of ThinQ and Strips (section 1), admission equivalence, and
  that records and counts are dead on success.
- PRICED: counts, the slot counts from disassembly, the measured stage rates, the atlas branch_miss and
  zeroing prices, the lb, and every item except R.
- UNKNOWN: the slot rate the fused loop achieves (this dominates the range: F2a spans 4.4 to 10.5 ms), the
  surviving share of the Pass 1 residual R, whether the predictor mixes the front's branches with the
  thin/thick branch badly, and the register allocation the compiler gives the fused loop.

## 9. Calibration note (#4010 twin-copy)
That false positive came from per-visit state charged as free: rank logging, reverse scatter and neighbour
probes. This body is the structural opposite, since it deletes the intermediate artefact and the bookkeeping
around it. The one exactness device it adds (per-word event hoisting, and post hoc admission with its
record count) is charged on every word and every thick run at 0.64 ms, about 1% of the budget. The risk to
this body is not phantom bookkeeping but fused-loop throughput: F2a and R together span 4.4 to 15.9 ms.
Search effort (this pricing, the objdump and the Python) is not charged. The price is charged decoder CPU
x1, summed over blocks, not measured whole-call wall time, which only the serial whole-call screen settles.

The shipped source contains a research-only `mtf-fold` feature (open.rs `begin_folded`, a decoupled
L1d-batched front feeding Pass 1). I read only its signature-level comments and no outcome for it. The body
priced here is different: it removes the record encoding and decoding, the split and merge, and the
outlined thick call, not only the record buffer traffic. A reviewer with outcome access should compare the
two before a lane build.

## 10. Verdict: promising
The central estimate is 45.4 ms. That is 11.1 ms (20%) under the 56.49 budget and saves about 21.6 ms,
roughly twice the bar. The slot-model cross-check gives 44.8 ms (51.6 ms at Pass 1's slot rate). Even the
case with every assumption pessimistic, 56.0 ms, stays under the budget, and lb 23.6 is far below it. The
estimate sits on the finalist line (45.19 ms), so finalist status depends on review.

Before any lane build, the cheapest decisive check is a callgrind and perf replay in a standalone
harness: the fused literal loop over the 16 captures' syms. It should show at most about 33 instructions
per thin literal, at least 2.7 slots per cycle, and mispredicts of at most about 1.5 per thick run. If the
loop falls to Pass 1's slot rate with full R, the saving shrinks to about 11 to 15 ms.

## Replay
Run from any directory with `python3 -I c2_replay.py` (numpy; it reads the captures and
research/cost-map/results/block-costs.tsv). It prints the counts, the three cases, R, k, the lb, the slot
floor and both slot-model cross-checks. Working copies are in /tmp/claude-0/s/467982003294/scratchpad/c2/
(counts.py, model.py, irmodel.py, price.py, front.s).

```python
import sys, csv
import numpy as np
INV = "/home/user/mibz2/research/explorations/paid-inversion-climb"
sys.path.insert(0, INV + "/captures")
from load import blocks, load
rows = []
for b in blocks():
    B = load(b); L = np.asarray(B.L)
    chg = np.flatnonzero(L[1:] != L[:-1]) + 1
    w = np.diff(np.concatenate(([0], chg, [len(L)])))          # maximal runs of L
    recs = int(np.sum((w + 126) // 127))                       # front records (cut at 127)
    rows.append(dict(n=B.n, m=len(B.S), strips=len(B.strips), cont=recs - len(w), long=int((w > 127).sum())))
X = np.array([[r['n'] - r['m'], r['strips']] for r in rows], float)
cc = np.linalg.lstsq(X, np.array([r['cont'] for r in rows], float), rcond=None)[0]
Xl = np.array([[r['cont'], r['strips']] for r in rows], float)
cl = np.linalg.lstsq(Xl, np.array([r['long'] for r in rows], float), rcond=None)[0]
bc = [r for r in csv.DictReader(open('/home/user/mibz2/research/cost-map/results/block-costs.tsv'), delimiter='\t') if r['is_open'] == '1']
S = lambda k: sum(int(r[k]) for r in bc)
n1, m1, s1, rec1, hs1 = S('n'), S('m'), S('strips'), S('mtf_runs'), S('huff_syms')
cont = cc[0] * (n1 - m1) + cc[1] * s1; lit = rec1 - cont; thin = lit - s1; thick = s1
long_ = cl[0] * cont + cl[1] * s1; words = hs1 / 64 + 233
print(f"blocks {len(bc)} recs {rec1:,} literals {lit:,.0f} thin {thin:,.0f} thick {thick:,} long {long_:,.0f} cont {cont:,.0f} words {words:,.0f}")
GHZ, BM, MTF, PASS1 = 4.91, 3.65e-6, 32.537, 34.534
cyc = lambda c: c / (GHZ * 1e6)
p1_miss = 1.358e6
ship = dict(thin_loop=cyc(thin * 4.25), thick_work=cyc((102 * thick + 13 * cont) / 2.2),
            other=cyc(rec1 / 3 + 0.738e6 * 7 / 2.5 + 49e3 * 90 + 233 * 2000 + 64e3 * 10 + 0.2e6) + 0.52,
            mispredicts=p1_miss * BM)
R = PASS1 - sum(ship.values())
k = (p1_miss - long_ - 0.08e6) / thick
def body(r_rem, r_add, thin_uops, spill, k, thick_cyc, fR, chunk):
    return {"F1": MTF - cyc(5 * (lit - long_) * r_rem) - (cyc(long_ * 85 / 3) + long_ * 2 * BM),
            "F2a": cyc(thin * thin_uops * r_add), "F2b": cyc(lit * spill * r_add), "F3": k * thick * BM,
            "F4": cyc(thick * thick_cyc), "F5": chunk, "F6": cyc(233 * 2000), "F7": 0.52,
            "F8a": cyc(words * 6 * r_add + 0.02 * lit * 4 * r_add), "F8b": cyc(words * 2 * r_add + thick * 5 * r_add),
            "R": fR * R}
for name, args in (("central", (0.30, 0.30, 8, 1, 1.47, 19, 0.5, 1.0)), ("low", (0.36, 0.25, 6, 0, 1.0, 14, 0.0, 0.9)),
                   ("high", (0.25, 0.36, 10, 2, 1.6, 29, 1.0, 1.3))):
    t = body(*args)
    print(name, round(sum(t.values()), 2), {a: round(v, 3) for a, v in t.items()})
lb = (MTF - cyc((lit - long_) * (5 * 0.25 + 2.6)) - (cyc(long_ * 85 / 3) + long_ * 2 * BM)) + cyc(thin * 6 * 0.25) + cyc(thick * 16 * 0.25) + cyc(49e3 * 30 * 0.25)
print("R", round(R, 2), "k", round(k, 2), "LB", round(lb, 2), "uop floor", round(cyc((lit * 18 + words * 31) * 0.25) + cyc(thin * 6 * 0.25) + cyc(thick * 16 * 0.25) + cyc(49e3 * 30 * 0.25), 2))
fs = 32.537 * 4.9145e6 * 0.749 * 4
slots = fs - 5 * (lit - long_) - 90 * long_ + 9 * thin + 48 * thick + 30 * 49e3 + 8 * words
for rate, fR in ((0.749 * 4, 0.5), (0.60 * 4, 0.0)):
    print(f"slot model rate {rate:.2f}/cyc: {slots / rate / 4.91e6 + (k * thick - 2 * long_) * BM + 0.52 + 0.1 + 0.7 + fR * R:.2f} ms")
```
Expected output: central 45.44, low 36.04, high 55.99, R 5.36, k 1.47, LB 23.65, uop floor 19.57, slot model 44.79 and 51.55.
