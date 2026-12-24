# Check: R2 lex-phrase-starts (claimed IMPOSSIBILITY, scoped)
State: FINAL. Build-free; script + output in `rounds/R2/checks/lex-phrase-starts/` (lbparse.py -> lbparse12.jsonl).

## Verdict: STOP SOUND in its stated scope (model RS), conditional on A-IND for the induction class. Keep it.

Counts. Re-read the raw outputs (aggregate233.out, aggregate_certify.out, price.out): n/r/v = 209,697,662 /
15,141,602 / 5,754,608, which matches census-text row "all". Head starts are 4,428,642, distinct tail samples
4,409,596, closure 10,027,896 and interior obligations 3,532,198, with 0 interior certificate failures. L3 is
exact on 233/233 blocks. Arithmetic recomputed:
- Tour navigation: 19,431,471 x 1.1477 + 2,622,542 x 5.9209 = 37.83 ms.
- Route I total: 63.40 ms. This exceeds the pf budget of 57.67 ms by 5.73, and the v-rescaled 58.27 by 5.13.
- Induction: 1.2203 r x 4.91 ns = 90.72 ms; adding the route I rest of 21.39 gives 112.11 ms.
- Break-even: 0.488 r for pf (that is 36.28 + 21.39 = 57.67) and 0.827 r for direct. Both are below the
  stops-ledger floor of 1.2203 r.

Price rows cited correctly: rand_hop_mlp_open_l2 1.33 (prices.md:90, i9p:4961), elim kernel floor 4.91 (prices.md:105, i9f:162).
The R1 C2 budget of 57.67 / 82.87 is in visit-lower-bound.md:137.

Rigour and scope.
- L1-L8 are standard results (Kasai/KMP and BMS) or exhaustively checked. The window reduction (Lemma Q) holds
  for every copy schedule, because each copy needs a source position. So the window is the toehold restated,
  with a price attached; this is not an artefact of the lex parse.
- The window-internal IMPOSSIBILITY rests on two things:
  (a) RS enumerates the acquisition classes (walk, tour, IET induction, Kempa sampling, pair walks, L8). This is
      an enumeration, not a theorem over all algorithms.
  (b) A-IND is an assumption, not proved. The file labels it correctly and names it as the reopen condition.

Escape tried (changed premise: drop the exact lex lengths and use certified-free lower bounds, giving a valid
non-lex parse that saves the 18.03 ms of lam gathers). On the 12 map blocks:
- One-level bounds give P/v = 1.52-1.63 phrases.
- Six head-level rounds give P/v = 1.27-1.43, but cost about r gathers per round.
- At about 1.55 v queries x 1.33 ns, the gathers come to about 11.9 ms. The roughly 0.55 v extra phrases cost
  about 7.9 ms in the decoder (holes slope 2.45-2.62 ns/phrase, extrapolated). Net, this is about 1.8 ms worse
  than route I.

So the exclusion of route I on pf survives this variant. The variant is a tour-class constructor anyway, so it
does not touch the window.

Strongest objection: the closure inside the window is conditional. It depends on A-IND (partial induction that
fixes (pi_H, d) in <= 0.488 r steps would reopen pf; <= 0.827 r would reopen direct). It also depends on RS
covering every non-tour source of Omega(v) SA values. The file's "next step" (measure the induction step count
at which (pi_H, d) is determined) is the right test.
