# Check: R3 pass1-without-arena (claimed STOP, exact null)
Status: FINAL. Verdict: **STOP CONFIRMED (sound in scope).** Corrected attributable saving: 0 ms x1.

## What was checked
- Decisive claim: Pass 1 does no arena-specific work. Re-read master 9792490c src/open.rs:398-438 (`take_thick`).
  It does continuation merging, `thin_of`, `push_strip(a,pos,w,thin_a)`, the primary split, mark, and `push_slow`.
  Every value is a P8 input (f_s = C[c]+thin_a+thick_rows[a], gap I-starts, D-ranks) or an Open wiring/chase input.
  The arena (nodes, flat_atom words, scatter, zero-width gap slots) is in elim_construct and is already credited
  in P8's replaced 47.84 ms. The claim holds.
- Exactness replay: `xcheck.txt` ALL OK on 23 blocks (16 fresh plus all 7 with p inside a thick run). Fresh
  recount on block 120 (not in the candidate's set): strips 3301, m 91,587 and records 58,295 all equal
  block-costs.tsv; f_s==lf, F-piece set and gap I-starts equal the oracle. `cex.py` replays: L=b^40 c a^40 has a
  single LF cycle and F-row 0 is reached by a later strip, so online pidx is impossible. The counterexample is valid.
- Counts: thin1 10,851,740 + thin2-16 3,534,847 + thick 755,015 + cont 1,179,332 = 16,320,934 records, which
  equals the stage-price record count.
- Prices: pass1 2.046 ns (prices.md:63, stale), pass1_thin_run 0.86 and pass1_thick_strip 12.1 (prices.md:115),
  branch_miss 3.65 (:103). The bottom-up total is 12.37+9.14+0.35 = 21.86 ms, and the arithmetic is right. The
  11.53 ms stale-vs-bottom-up gap is correctly not booked as a saving.

## Missing charges / caveats
- None that change the null. The P8-side table numbers (0.97-3.47 ms vs a 5.88 ms charge) use DERIVED uop and VM
  proxies and are conditional. The P8 body is already VM-rejected (P9), so they are moot.
- Small inconsistency, not decisive: the bottom-up 21.86 ms exceeds the stage's own 10T floor of 17.38 ms
  (1.065 ns). The pf column is mixed with i9p primitive rows. The re-measure the candidate recommends resolves it.

## Strongest objection (an escape outside the scope, not a flaw)
The null is close to definitional, because the scope fixes the consumer: LIMIT-16 R, Q-based wiring and
chase/spell. The bulk of Pass 1 is thin-queue stores (12.37 ms of 21.86 ms). They exist only because wiring
needs Q_a (D-ranks of every retained row). A representation whose consumer needs no per-retained-row queue
escapes this stop. Examples: links acquired lazily from runs at walk time, or a retained threshold far above 16
so that thin rows are walked rather than linked. That changed premise ("the consumer does not need Q") is the
only route by which Pass 1 shrinks, and it must also pay to acquire the rows it no longer links. That is a
consumer-design question, not "Pass 1 without arena".
