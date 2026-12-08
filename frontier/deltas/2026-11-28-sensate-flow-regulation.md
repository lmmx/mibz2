claim: sensate-flow-regulation
by: claude-code
outcome: partial
evidence: frontier/tools/swarm.py (flow_decide, run_charge, replay, `flux replay`); tests/test_swarm.py FlowRuleTests + three CLI tests (57/57); frontier/flux/README.md replay table; frontier/swarm.toml flux_max_rate = 4; frontier/SWARM.md "Before each creation"

**What was asked:** regulate flux recruitment *rate* from sensed absorption and congestion, pairing each restraint with the constructive action that would remove it (#1429), on the frozen traces from #1441.
**What I found:** a small additive-increase rule at the existing atomic charge reproduces every hand-worked window on the four frozen traces.
- **Admissions per window:** rule 2/0/0/stop on run 03c7dc (actual 6/2/2/0; fixed-4 baseline 4/4/4/stop), abundant 21 (fixed 24), congestion 11 (fixed 28), depleting 5 (fixed 7).
- **03c7dc:** the rule holds recruitment at 21:34, with four PRs pending and two resolved, and points at the pending reviews. At 21:42 it holds on the unreviewed duplicate of #1411 and points at the incident. Those are exactly the two windows in which the real run's four extra admissions entered.
- **Decisions only:** the traces are exogenous, so this is a difference in decisions, not a measured gain in useful work.
**What changed:**
- **The rule (`flow_decide`, pure):** windows are `flux_check_minutes` long. Rate starts at 2. Each window it rises by 1 when absorbed (useful >= last window's admitted), holds when partly absorbed, halves (never below 1) when nothing was absorbed, and restarts at 1 after a pause. It never exceeds the new owner ceiling `flux_max_rate` (4, a ceiling only). No credit is carried across windows, and a lowered ceiling or 0 applies at once.
- **Pauses:** an unreviewed duplicate, or congestion (pending > max(2, useful)), pauses the rate to 0.
- **Deferrals:** a full house or zero spare work admits nobody but leaves the rate alone. Each reason names its repair, or "nothing to repair here".
- **`run charge`:** now also takes `--useful --pending --duplicates --capability-blocked --reliable 1`. An unknown or unreliable observation is a refusal (exit 1, stop recruitment, as before). A flow deferral exits 3: nothing is charged and the run continues. The deferral reason is written to the run record only when it changes, and `brief` already prints it, so `frontier.py` is untouched (ship-completion-pressure holds it).
- **Unchanged:** CAS charging, the deadline, live and total caps, no refund, quiet, drain and the pointer check.
- **Other files:** `swarm.py flux replay FILE... [--fixed N]` runs the rule over a trace. SWARM.md's charge bullet is rewritten, and flux/README.md gains the replay table.
**What's next:**
- **Review:** independent review of the exact head (done_when; this changes flux admission enforcement). The claim is at `review` with this PR.
- **Next authorised flux run:** the custodian passes the five new observations at each checkpoint. Read the record's `flow` and `reason` against the run's actual dispositions. That is the first real readback.
**Caveats:**
- **Lag:** `useful` lags admissions by a contribution's duration, often longer than a 5-minute window. Under slow contributions the rate settles near 1 a window. That is conservative by design; whether it is too slow is for the readback.
- **Estimated inputs:** pending and duplicates are custodian counts, not yet sensed by the tool. The congestion threshold is a judgement, recorded here and in the docstring, and not tuned on the traces.
- **Hand-worked expectations:** the per-window expectations were worked by hand before the first replay but not committed before it.
**Incidents:** none
**Utility:** 2 | flux recruitment can now go slower without reducing capacity, and says why and what would clear it; real benefit awaits a run's readback.
