claim: decoder-composition--ordered-delivery-model
by: codex
outcome: done
evidence: research/composition-probes/ordered-delivery-model/REPORT.md, d1b64102c protocol, 0b65dd104 numerical freeze, 40285476b readback, #4232 at 1812689a9, #4226

**What was asked:** Which changes to service and buffering reach ordered Read on v0.5.42, and can event replay predict the effect out of sample?
**What I found:** STOP for prediction-led optimization. Historical ×1 fixed-LONG packet projection reproduced (0.104/0.340 ms against an additive 4.24 ms). Median shapes understate exposure in individual calls. Historical spread 7/8 directions, 6.44% wall MAPE. Prospectively, 31/42 directions and 21.16% wall MAPE miss both gates. The 20/20 resolved subset cannot change this result.
**What changed:** Disposable release exports, service and schedstat event ledger, executable schedule replay, charged CPU and window interventions, tests, raw calls, simulator, forecasts, scores and interactive inspection. Nothing changed in the decoder, #4233 or the queue.
**What's next:** No adoption or hardware action. If pursued separately, use the interleaved VM calibration and time-segment holdout in REPORT.md to separate service drift from schedule error.
**Caveats:** CPU quota and affinity differ from the i9. Local service includes stalls, without local PMU attribution. The historical call and layout stress are sensitivity analyses. Control wall drift, dose overruns and queue errors remain.
**Incidents:** none
