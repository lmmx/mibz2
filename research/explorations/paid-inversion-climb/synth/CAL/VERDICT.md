# Blind calibration verdict (contract rule 8)

Run: workflow pic-calib, run wf_f7522f89-fa8 (9 agents: price, independent check and adversarial review for
each control; the workers saw no prior outcome). Files: C1-C3 price/check/review in this directory.
Units: x1 CPU ms over the 233 Open blocks, route 10t_direct, release 0.5.35; bar 10.58.

| control | required | price (lb / est / bookkeeping) | check | review | result |
|---|---|---|---|---|---|
| C1 #4010 twin copies (measured bookkeeping 71.7 against 17.6 allowed) | rejected, bookkeeping within 2x of 71.7 = [35.9, 143.4] | 150.78 / 190.19 / **29.44**, prune | 157.2 / 216.0 / **55.56**, prune | 159.55 / 213.4 / **52.45**, prune | rejected at every stage; bookkeeping inside the band at check (0.78x) and review (0.73x), outside it at the single pricer (0.41x) |
| C2 #3940 front ranks (measured SMALL GAIN: x4 0.960 [0.952, 0.967], distinct 0.987) | not rejected | 23.65 / 45.44 / 0.64, promising | 25.05 / 46.07 / 0.91, promising | 25.49 / 46.46 / 0.92, promising | not rejected (saving 20.0-21.6, about 1.95x the bar) |
| C3 #3993 ordered phrase column (8.77 ns a run against 2.82 allowed) | rejected | 28.8 / 88.5 / 84.7, prune | 28.8 / 97.6 / 93.1, prune | 31.2 / 102.4 / 97.0, prune | rejected at every stage |

**Verdict: PASS at the checked stage** (inventor price plus independent check, which is the climb's screen: its
merge takes the smaller saving of inventor and checker). **The single pricer alone FAILS** the bookkeeping
condition (29.44 is 0.41x of 71.7), so no candidate may enter the native lane on an unchecked price. Native
implementation and serial timing are open from 2026-12-24T18:15Z for candidates the climb shortlists
(est >= bar, numbers reproduced by the checker, semantics checked or proved).

Pricing errors carried into the vocabulary (vocab/prices.md, calibration section):
- Checked bookkeeping on copy/skip bodies is still optimistic by about 1.3x (0.73-0.78x of the measured 71.7).
- Realisation of a true positive: the checked screen predicts about 21.0 ms x1 for #3940; its measured x4 wall
  ratio 0.960 is about 5.4 ms wall, about 14.1 ms x1 at 0.385 ms wall a ms x1 (0.67x of the prediction), and
  distinct 0.987 is about 4.6 ms x1 (about 0.22-0.33x). One calibration point, from a front-CPU body; it may not
  transfer to memory-traffic bodies.
- The review's structural test is a cheap pre-filter: price each side of a copy/skip body (where work is saved,
  where work is added) with free bookkeeping first; the twin-copy body nets at most 7.62 on the chase side and
  loses in emit, so it fails before any bookkeeping is priced.

## Correction (2026-12-24T19:00Z)

The rule-8 verdict above (C1 rejected, C2 kept, C3 rejected; PASS at the checked stage) is unaffected. The
"realisation factor 0.67x" quoted beside it is withdrawn: it divided a whole-process wall ratio, not the call.
On the call, #3940 realised 1.16-1.29x the checked estimate (synth/C/w-route-stop--verify-accounting.md and
-factor-heldout.md; vocab/prices.md, "Corrections from the route-STOP verification").
