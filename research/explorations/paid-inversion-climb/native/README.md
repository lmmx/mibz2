# Native lane (narrow): one checked climb body at a time

Admission (principal, 2026-12-24T19:10Z): a climb body enters when its checked or inventor realistic saving clears
the 10.58 ms x1 bar with a charged ceiling at least 1.3x the bar, rule 8 has passed (synth/CAL/VERDICT.md), and
its build can overlap its own adversarial check; timing waits for that check. Script:
synth/workflow/pic-native.js (build -> independent review -> gated serial screen). Each body gets
native/<key>/{BUILD,REVIEW,SCREEN}.md, its PATCH.py (cand_kernel.py) and small logs; the scratch tree is
/home/user/scratch/pic/kernel/cand-<key>. Timings hold /home/user/scratch/pic/timing.lock, wait for a one-minute
load below 1.0 and pin one core. No CPU-cycle counters exist on this VM (msr PMU: tsc and smi only), so kernel
decisions are paired tier ratios.

| key | body | tier | run | admitted on | status |
|---|---|---|---|---|---|
| csp | S1 class-split page spelling (synth/INV1/spelling.md s2) | L | wf_5b9581d1-ba6 | inventor 16.05 / 10.93; check (synth/INV1/spelling--1--check.md) marginal, exact, checked 15.15 / 7.7 (band 6.6-10.3) | **STOP** (exact, reviewed; timed x1 0.9717 [0.9483, 0.9957] default, 0.9847 [0.9659, 1.0040] jcc32; projected 1.0-3.6 ms x1; chase +1.9-2.0 VM ms for the class tables and pi load): SCREEN.md s6 |
