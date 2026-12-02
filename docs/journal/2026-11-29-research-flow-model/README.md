# Open model: anticipatory replenishment and bounded research flow

29 November 2026. Follow-up to [research flow and workstation occupancy](../2026-11-29-research-flow-and-workstation-occupancy.md). This is an illustrative model and local simulation, not calibrated telemetry, a live pressure rule, a new scheduling policy or an adoption verdict.

## Formulation

The existing workstation pressure is reactive: workstation_pressure() in frontier/tools/frontier.py returns inactive when the repository-local queue state is replenished. This is a supply predicate, not an estimate of machine availability or remaining work. It cannot distinguish one short remaining experiment from a long covered interval. Starvation may be predictable before the queue empties.

Define each distinct useful validation obligation as a chain of states: unprepared, preparing, review-ready, reviewed/CI, ready, running, evidence returned, dispositioned. The research participant pool supplies preparation, review and readback; CI and the workstation are other stations. Exact-pin evidence and admissible transitions are guards. A held, external, owner-blocked, unknown or already-covered action must not be projected as new takeable supply. Reuse the existing dependency projection and ownership CAS; no parallel scheduler.

At a fresh observation, construct S = {(a_i, b_i)} of projected experiment arrivals and remaining machine service in minutes relative to now. Current ready/running jobs have a_i = 0; use remaining service for running work, not the full registered duration. Future arrivals are conditional estimates, not ready jobs. Count each underlying obligation once. Estimate readiness via the remaining critical path (including the distribution of review, CI, and admission waiting). Do not sum times of parallel dependencies or credit an unacquired action as committed supply. Keep availability/unknown distinct, use uncertainty intervals and report forecast assumptions; a missing observation is not a zero.

For an available serial work-conserving machine, let G_H(S) be predicted idle minutes within a horizon H under the projected supply, obtainable by a simple arrival/service replay. For an eligible action j leading to additional projected supply (L_j, B_j), its marginal avoided gap is

    Delta_j = G_H(S) - G_H(S union {(L_j, B_j)}).

This is conditional, model-derived machine time, not guaranteed saved elapsed time or research value. The simple slack diagnostic is D_j - L_j, where D_j is when existing contiguous supply runs out. A negative slack indicates a risk of idle time. A 25-minute running job with no successor and a 60-minute preparation path already has a 35-minute prospective gap. Taking the action now may avert a *later* part of the gap, not necessarily the unavoidable first 35 minutes.

Select a horizon by out-of-sample prediction and useful decision lead time, not by declaring a new universal priority. A validated projection would expose forecast gap, coverage duration, uncertain inputs, and a small set of distinct existing eligible actions that reduce the gap, with estimated effort, research value and age. Use the existing safety/release precedence and atomic ownership. Pressure should subside when covered supply or in-progress work sufficiently fills the forecast; do not turn all workstation-related ideas into P1, or optimise occupancy with obsolete or unimportant runs. Work-in-progress limits remain constraints, not targets. An unavailable machine changes the opportunity, and an unknown state cannot justify a new launch.

Lead-time pressure is a related but distinct signal: an old, valuable, validated opportunity with an eligible next step may be stranded even when the workstation is fully occupied. Estimate its residence by stage and time to useful outcome; compare cohorts including censored and killed work. Do not simply promote every old card. The experiment below isolates supply timing rather than pretending to solve both controls at once.

## Local simulation (synthetic, no physical experiment)

Reproduce with Python 3: python flow_sim.py > results.csv. Five sanity assertions exercise the forecast calculation. Local execution completed for 200 paired seeds (0–199) per comparison, five workloads, seven policy/cap/horizon combinations: 7,000 eight-hour simulations. Two continuously available abstract participant slots, one continuously available serial workstation, finite upstream work-in-progress cap, identical underlying arrivals/service draws within each seed. Nonpreemptive work in one-minute steps, no extra agents or increased total budget. Agent time not assigned to a preparation, review or readback action is spent on an illustrative 20-minute other-research block. Other-research output is not modelled. All policies prioritise returned evidence readback. Base discretionary choice probability 0.25 at each free-agent decision. Eligibility excludes in-progress stages; one agent changes the shared state before the next chooses. This is not a model of actual harness concurrency, identity or custody.

Nominal durations are hypothetical uniform integer minutes: preparation 15–35, review 6–12, CI 15–30, physical service 18–32, readback 4–10. Balanced arrivals every 19–32 min; sparse every 50–85; burst 18 at t=0; slow-prep preparation 35–65; hardware-bound arrivals every 10–20, preparation 5–15, CI 5–12, hardware service 35–50. Synthetic pass probability 0.55, fixed per job across policies; pass counts are not predicted production gains. No release stage, pin invalidation, offline machine, review disputes, path conflicts, or actual pulse admission model. Durations are not statistically fitted to the journal observation. Unknown readings are tested by the pure forecast function, not simulated as stochastic outages.

Compare reactive (boost when ready/running supply absent), always (boost every eligible supply action subject to cap), and forecast (boost if the hypothetical additional experiment reduces idle minutes within H, or use reactive fallback when supply empty). The forecast uses nominal stage estimates, elapsed times, and optimistic conditional credit for active prep/review; it does not peek at sampled service durations or future arrivals. Unstarted review is not credited. The sensitivity arm uses deliberately optimistic short estimates. Identical priorities and cap for the core comparisons. Horizons and caps are illustrative, not selected as deployment parameters.

Selected results (means across seeds):

| Scenario | Reactive occupancy | Forecast occupancy (cap 3, H=90) | Dispositions reactive / forecast | Other work min reactive / forecast |
|---|---:|---:|---:|---:|
| Balanced | 52.0% | 66.9% | 9.43 / 12.06 | 501 / 380 |
| Sparse | 33.0% | 33.9% | 5.91 / 6.12 | 670 / 664 |
| Burst | 54.8% | 69.3% | 9.82 / 12.48 | 483 / 366 |
| Slow preparation | 43.5% | 50.4% | 7.84 / 9.12 | 316 / 223 |
| Hardware-bound | 79.9% | 94.3% | 8.34 / 9.84 | 702 / 649 |

In balanced, occupancy difference +14.93 points (paired synthetic 95% t interval +14.37 to +15.48), dispositions +2.63 (+2.51 to +2.75), other work -120.86 agent-minutes (-124.90 to -116.82). These intervals describe Monte Carlo variation under assumed inputs, not uncertainty about real system benefit.

Crucial negative control: forecast at cap 3 / H=90 produces exactly the same outcomes as always prioritising validation in all five scenarios. Improving occupancy alone therefore establishes no distinctive value of prediction. It also diverts agent time from other research. Sparse demand cannot be repaired by scheduling pressure.

At higher inventory cap 5 in the hardware-bound scenario, always and H=60 forecast both achieve 94.3% occupancy and 9.84 dispositions; forecast saves 38.26 agent-minutes for other work and average ready inventory drops from 2.61 to 0.83. Paired differences: occupancy -0.008 points [-0.020, +0.004]; dispositions +0.010 [-0.027, +0.047]; other work +38.26 [36.51, 40.01]; ready inventory -1.787 [-1.813, -1.761]. This is a simulated conditional example of the intended feedback effect: switch off attraction before overproduction. The same short horizon in balanced cap 5 loses 6.37 occupancy points and 1.12 dispositions relative to always, while returning 72.56 agent-minutes. Optimistic duration estimates at H=90 often collapse back to always. Thus calibration and an explicit opportunity-cost comparison are essential. Completed-job mean lead time is selection-biased; results.csv also reports mean restricted residence for all arrivals and number censored at the horizon.

## Pulse and adoption

A strict drain barrier can produce a recurring gap: if a generation supplies B minutes of useful hardware service and the next generation cannot begin preparation until all of that service has ended, a further L minutes to its first ready run implies occupancy no greater than B/(B+L) in that stylised repeat cycle, absent other supply. This is an analytical limiting case, not an implementation-specific simulation of pulse. The first observed pulse generation is not enough to estimate L or B. Preparation concurrent with running work, multi-experiment supply, and varied custody times change the calculation. Test this against real generation traces rather than infer pulse failure.

## Next evidence before a live pressure

1. Reconstruct exact-pin, distinct-chain arrival, service, wait, review and disposition histories from noticeboard, queue, PR and hold records; distinguish active effort from elapsed time and offline time from idle time. Workstation telemetry or an explicit availability observation is needed. Do not collect private agent transcripts.
2. Estimate stage-conditioned readiness and residual service with censoring; validate on later, held-out traces. Compare a naive constant-priority / bounded inventory rule, the current reactive predicate, and forecast variants. Use matched capacity, and record displaced research and stale work, not just utilisation.
3. A shadow briefing could display known/unknown forecast gap and its source, candidate dependency actions and actual subsequent outcomes, without changing ordering or launch. Only independently verified eligibility, no new permission or admissions, deduplication across roots/pins, preserve quiet/owner guards, no invented deadline.
4. Measure prospective forecast error and marginal relief. Register a meaningful acceptance/stop rule before changing priority, and include evidence-to-disposition, adoption/release lead time, pending inventory, and effect on valuable non-workstation research. If constant prioritisation or a simpler coverage threshold suffices, reject the more complex predictor.

**Disposition:** open, illustrative hypothesis with runnable counterfactuals. No change to frontier.py, queue, priorities, thresholds, launch, live swarm or physical hardware. The current result is evidence about the synthetic model only.
