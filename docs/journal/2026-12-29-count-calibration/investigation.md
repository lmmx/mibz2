# Calibration audit of the long-visit and page-fragment counts

**ChatGPT Astra chat · Tuesday 29 December 2026 · London**  
[Practical decision](README.md) · [Executable audit](calibration.py) · [Numerical readback](results.txt) · [Disjoint test ledger](holdout.tsv)

Everything below is relative to [37a2eab](https://github.com/lmmx/mibz2/tree/37a2eab79a9c0d0b455efd75ecc2af248cf847b7). The earlier [tour study](../2026-12-29-tour-observations/investigation.md) tested what the implementation and recorder count. This entry tests whether their discrepancies reach a price and whether correcting them predicts an existing timing target better. It introduces no new timing equation.

## 1. Fix the observation before testing a model

For Open block $i$ let $L_i$ be [the old hook count](../../../research/cost-map/results/block-costs.tsv), $S_i$ the long visits in the sealed walk before edits, $P_i$ the programme visits after RLE1 edits and $d_i=S_i-L_i$. Use the original block ID, never row position across the full and Open-only tables. The script checks the following identities per block.

- From the [distillate footprint](../../../research/distillate/results/footprint-233.tsv), LONG loads minus stores equals $S_i$. [Every long visit](../../../research/distillate/src/tour.rs#L207-L237) has one bounds load and matched copy loads and stores.
- The [carried-facts census](../../../research/composition-probes/carried-facts/results/counts.tsv) gives the same `longs` and $d_i$ equals `legacy_inner`. The [previous replay](../2026-12-29-tour-observations/evidence.py) isolates the nested tail entered after a long hit inside a chunk that began fast. The [patch](../../../research/cost-map/patch_wt.py#L409-L462) misses that site.
- The identity arm of [edits.tsv](../../../research/composition-probes/ordered-phrase-column/edits.tsv) gives the same `sealed_long` and a distinct `post_long`. Both the [limit sweep](../../../research/atlas-pricing/results/limit-sweep-233.tsv) and [parameter grid](../../../research/cost-map/results/param-sweep-grid.tsv) at 16/16 agree with the sealed total. The [kernel readback](../../../research/explorations/long-visit-residual/results/totals.tsv) at the Wikidata code count agrees with the edited total.

| Feature | Sum | Change | Affected blocks |
|---|---:|---:|---:|
| Probed $L$ | 1,707,792 | Reference | — |
| Sealed $S$ | 1,708,133 | +341 vs probes | 30 |
| Edited $P$ | 1,708,051 | −82 vs sealed | 8 |

The post-edit difference from the hooks is +259 in aggregate. The signed edit changes arise from how the programme spells runs. The [23 December reconciliation](../2026-12-23-cost-map-reconciliation.md) had already identified the aggregate kernel/planner mismatch. The [ordered-phrase replay](../../../research/composition-probes/ordered-phrase-column/replay.py#L65-L90) separates the two causes.

## 2. Which consumers are exposed?

This audit followed the recorded column, the serialised prices it feeds and the recorder’s EVAC records through the repository's model entry points. A shared field name does not establish a shared producer.

| Consumer | Dependency and implication |
|---|---|
| [Cost-map analysis](../../../research/cost-map/analyze.py#L375-L418) | Eight archived regression rows use $L$. These cover VM direct spelling with rows and optionally plain evacuated codes, VM settled walk and i9 walk variants. The rows-only alternatives have no long regressor. |
| [i9 price calibration](../../../research/cost-map/calibrate_i9.py#L375-L435) | Regresses per-block settled walk against intercept, `m`, $L$ and `rle1_runs` for default and jcc32, one and ten workers, minima and medians. Four of these eight overlap the analysis rows, leaving 12 distinct specifications across the two sources. The [exploratory refit](../../../research/explorations/long-visit-residual/refit_m3.py) reads the same column. |
| [Atlas primitive](../../../research/cost-map/calibrate_i9.py#L1008-L1020) | `word_copy_long_exit` is the two-decimal default minimum slope, 15.67 or 14.11 ns. [Atlas calibration](../../../research/atlas-pricing/calibrate.py#L195-L222), [retrospective](../../../research/atlas-pricing/retrospective.py#L27-L64), [whole-span](../../../research/whole-span/span_model.py#L100-L160) and [the primitive ledger](../../../research/explorations/ground-up-decoder/ledger.py) use both a historical count and this price. A [candidate sweep](../../../research/atlas-pricing/price_candidates.py#L125-L193) can use the price on its own counts. The short-word primitive is a literal in the generator, with a historical decomposition in its provenance. It is not automatically refitted with the long slope. |
| [Historical planner 0.5.33](../../../research/cost-map/plan.py#L605-L669) | The stage anchors are [priced per row](../../../research/cost-map/calibrate_i9.py#L209-L229). The long feature enters the relative scale with fixed 0.40 direct or 0.31 fused shares when the long and row ratios differ by more than 0.0001. The 341 change clears this threshold. The code does not substitute the fitted m3 slope into those shares. |
| [Planner 0.5.35](../../../research/cost-map/plan.py#L308-L334) | Retains $L$ in the count basis but weights the long term with the [independent kernel contrast](../../../research/cost-map/calibrate_release.py#L237-L260). The unit comes from 8,540,255 visits over five passes of $P$, not five passes of $L$. Ten-thread pricing scales by clock. Disabling the long term shifts its weight to rows. |
| [Parameter sweep](../../../research/cost-map/sweep_params.py#L386-L411) and [ordered-phrase pricing](../../../research/composition-probes/ordered-phrase-column/cost.py#L120-L134) | The former overrides counts from its own grid against the historical planner baseline. Even its reference cell can therefore exhibit a small long-count shift. The latter deliberately adds the change in edited visits to the historical anchor. This preserves zero change for the identity candidate. |
| [Scheduling simulation](../../../research/cost-map/simulate_scheduling.py#L83-L133), [decoder-algebra calibration](../../../research/composition-probes/decoder-algebra/calibrate.py#L27-L48) | The scheduler reads $L$ for descriptive heterogeneity but prices the walk from measured m3 times. The algebra census copies $L$ for reconciliation. Neither operation is another fit of the missing visits. |
| [Distillate timing projection](../../../research/distillate/i9/predict.py#L45-L90) | Consumes actual log records and memory projections. It does not reconstruct its work from $L$ or a rounded-up whole suffix. See §6. |

The [Python planner and CLI have different release defaults](../../../research/cost-map/README.md#L13-L21). The script names both profiles explicitly. The [planner also flags stale stage measurements](../../../research/cost-map/plan.py#L336-L366). The historic m3 targets cannot validate a modern whole-decoder wall.

## 3. Frozen prices, same execution

For a linear timing estimate in microseconds with a long slope $b$ in ns per visit, changing the input alone gives

$$
\Delta\hat t_i=b\,d_i/1000.
$$

The archived [i9 coefficients](../../../research/cost-map/results/i9-prices.json) and [analysis coefficients](../../../research/cost-map/results/analysis-summary.json) use different slope units. The replay converts to microseconds, checks all original least-squares solutions and their reported RMSEs, and then uses the published values unchanged. Every unaffected row has zero prediction change.

| Target on all 233 blocks | Frozen slope, ns | Sum shift, µs | Largest block shift, µs | Original → corrected RMSE, µs |
|---|---:|---:|---:|---:|
| i9 default, 1 worker min | 15.673811 | 5.344770 | 0.360498 | 9.638412 → 9.637179 |
| i9 default, 10 workers min | 14.105613 | 4.810014 | 0.324429 | 13.060726 → 13.059797 |
| VM direct median, two regressors | 31.264106 | 10.661060 | 0.719074 | 14.301240 → 14.311078 |
| VM walk minimum | 11.357566 | 3.872930 | 0.261224 | 25.052824 → 25.057792 |

These are in-sample diagnostics. A sum of block times in a ten-worker run is not an elapsed wall. Replaying [the atlas walk formula](../../../research/atlas-pricing/calibrate.py#L195-L222) with its own fixed chase, spelling and settlement terms gives RMSE 37.055964 → 37.076740 µs at one worker and 17.549077 → 17.553226 at ten. The same work correction can help one model and hurt another on the same observations. Rounding the full refits as the primitive generator does would move 15.67 to 15.68 ns and leave 14.11 unchanged. This is a sensitivity result only.

### Through the actual planner

I called `CostPlanner.predict` with only `counts_override_x1["long_spells"]` changed, leaving the measured stage anchors, price tables and historical reference counts frozen. The following **x4 predicted wall shifts in µs** quantify what a mismatched candidate basis can introduce. There was no algorithm change.

| Profile and candidate count | 1t | 1t fused | 10t direct | 10t stream | 10t parallel fused |
|---|---:|---:|---:|---:|---:|
| 0.5.33, sealed | 12.034 | 13.221 | 4.646 | 0 | 1.491 |
| 0.5.35, sealed | 11.860 | 11.860 | 1.339 | 0 | 1.284 |
| 0.5.35, edited | 9.008 | 9.008 | 1.017 | 0 | 0.975 |

Streaming stays scanner-bound despite a positive CPU change. Two controls pass for all five routes on both releases. Disabling the term removes the count-only CPU change. Aligning the sealed count on both sides keeps the original unchanged wall. The latter follows from the anchored ratios, even though a change of basis can reallocate the 0.5.35 stage weights. It says nothing about accuracy away from the anchor.

The [physical kernel readback](../../../research/explorations/long-visit-residual/pmu-i9/readback/score.txt) offers two distinct data chunks. The x1 price of 8.685 ns is 1.90% above c00’s 8.523 and 1.15% above c07’s 8.586. This checks transport of the kernel price. Neither chunk supplies the matched original and corrected feature vectors with full settled-walk times needed to compare those regressions. The [kernel study](../2026-12-22-long-visit-residual.md#L321-L329) explicitly distinguishes that bracket from evacuation and settlement.

## 4. What did the coefficients absorb?

There are two different questions. With an intercept, a least-squares fit matches the training mean. A corrected full-data refit therefore cancels the frozen increase in the sum **by construction**. That cannot identify the marginal cost of the missed work.

We can also measure exactly how much of the omitted count pattern the historical regressors can represent. Write $A$ for the old design (intercept, rows, probed longs, runs), $B=A+d e_j^\top$ for the corrected design and $j$ for the long column. Let $a,b$ be the two ordinary least-squares solutions in µs units. With $r_B=y-Bb$, define $g=A^+d$ using the least-squares inverse. Substitution into $a=A^+y$ gives

$$
a-b=g b_j+A^+r_B,\qquad
Bb-Aa=(d-Ag)b_j-AA^+r_B.
$$

The second term matters. The new residual is orthogonal to the **new** columns. It need not be orthogonal to the historical long column. The script verifies both identities numerically. This projects a known counting error onto the existing model space. It does not introduce any feature into the timing model.

For the full 233, the old design spans **9.2632% of the squared count discrepancy including the mean**. After centring, $1-\lVert d-Ag\rVert^2/\lVert d-\bar d\rVert^2$ is only **0.000741**. Nearly all the representable part is the constant offset. The residual count component at the corrected slope has RMS 0.0721 µs per block at one worker and 0.0649 µs at ten. Those scales are much smaller than the walk residuals.

| Default minimum | Old → new long slope, ns | Old minus new | From projected counts | From corrected residual |
|---|---:|---:|---:|---:|
| 1 worker | 15.673811 → 15.676105 | −0.002294 | −0.001017 | −0.001277 |
| 10 workers | 14.105613 → 14.108048 | −0.002436 | −0.000915 | −0.001521 |

The intercepts move from 0.8912 to 0.8591 µs and from 5.6884 to 5.6583 µs respectively. The row and run coefficients also change. The direction contradicts the simple hypothesis that the old long slope had inflated to compensate for undercounting. The algebra identifies redistribution within a fit. It cannot tell us whether visits in the checked tail have the same physical cost as other visits. In particular, treating $b_j d$ as a physical cost would assume just that. The separately measured 0.5.35 kernel unit never used $L$ as its denominator.

## 5. Does recalibration help held-out predictions?

### Protocol

Use the archived regression specifications with intercepts, unweighted rows and their original response statistics. Keep all 25 repetitions of a block together. Compare three predictions on precisely the same test rows.

1. **Old** fits the historical design on training blocks and uses $L$ at test.
2. **Frozen** takes the identical training coefficients and uses $S$ at test.
3. **Refit** replaces $L$ with $S$ in training and at test. All other columns and response values remain fixed.

Unlike §3, none of these three arms uses coefficients fitted to the test outcomes. An old published fit already used all 233, so evaluating its stored coefficients on a subset could not supply this test. Error is prediction minus measurement. Report pooled block RMSE and the paired change in mean absolute error. The [results](results.txt) include all 12 specifications, including less favourable results. We keep each build, worker count and target separate. Minima and medians from the same run are dependent.

**Existing split.** Reuse the [first 117 Open blocks and last 116](../../../research/composition-probes/ordered-phrase-column/main.rs#L73-L83). Training contains 14 affected blocks and 145 missed visits. Test contains 16 and 196. This is the repository's established block split, retrospectively applied here. On default minima, refit minus old RMSE is +3.135 ns at one worker and −0.807 ns at ten. The 16 affected hold blocks alone give 4.6302 → 4.7083 µs at one worker and 10.4698 → 10.4158 µs at ten. Refitting also moves the 100 unaffected test predictions. Frozen price substitution leaves them exactly unchanged.

**Disjoint source windows.** The previous split crosses window w05. Use the [manifest](../../../bench/wikidata.json) to assign all 431 block IDs to windows before filtering to Open. Train on w00–w05 and test on w06–w11, moving one unaffected hold block into training. This gives 118 training and 115 test blocks. [Per-block predictions](holdout.tsv) include the measurements and all three arms for the default minimum targets.

| Disjoint test, µs/block RMSE | Old | Frozen | Refit | Refit minus old, ns |
|---|---:|---:|---:|---:|
| i9 1 worker min | 8.836070 | 8.842707 | 8.839267 | +3.197 |
| i9 10 workers min | 13.376555 | 13.369203 | 13.375590 | −0.965 |
| i9 1 worker median | 9.366800 | 9.366836 | 9.363987 | −2.813 |
| i9 10 workers median | 49.032900 | 49.032432 | 49.032850 | −0.050 |
| VM direct median, two regressors | 15.719690 | 15.722083 | 15.731265 | +11.575 |
| VM direct median, three regressors | 15.884190 | 15.882201 | 15.892388 | +8.197 |
| VM settled minimum | 30.920454 | 30.935160 | 30.928609 | +8.155 |

At one worker the refit partially recovers the frozen loss but still loses to the original. At ten workers the frozen correction beats the refit. The changes in mean absolute error for the two default minimum targets are +1.778 and −3.623 ns. A better in-sample RMSE is insufficient to choose a price.

**Sensitivity to which windows were held.** Rotate one entire window out, train on the other eleven and pool the 233 out-of-fold predictions. Refitting improves default minimum RMSE by 7.055 ns and 3.275 ns respectively, winning 8/12 and 7/12 windows. VM direct two-regressor RMSE worsens by 12.382 ns. The one-worker i9 direction changes relative to the fixed split. Even with the 117 training blocks fixed, leaving just one window out of the test score can reverse the sign for either worker setting. The fold scores share training data. Treating them as independent replications would overstate the evidence.

**Limit of independence.** These are genuine held-out predictions with respect to estimation of these coefficients, on previously studied measurements. The historical feature choices were developed with access to this corpus. The same measurement campaign, machine and source dump remain common, and parallel blocks can share worker conditions. The [atlas comparison called held-out](../../../research/atlas-pricing/calibrate.py#L229-L263) uses a different research implementation and aggregate constructor/consumer timings. Its primitive price also derives from all 233. Neither that comparison nor the distinct programme-kernel chunks isolate generalisation of the corrected walk fit. I found no untouched matched external corpus and timing campaign for that comparison.

## 6. The store discrepancy has a different status

The [EVAC projection](../2026-12-29-tour-observations/investigation.md#work-after-the-handoff) groups **each** copied fragment into 64-byte records. With packed u16, merging the suffix would predict 254,581 stores against 257,675 actual recorder stores. The deficit of 3,094 is accompanied by 3,094 loads. Payload bytes are unchanged. These are recorder records, not retired instructions.

- The VM variant with `evac_codes` takes the plain code count. The script verifies the column against the plain ledger. There is no store-count term. [Whole-span](../../../research/whole-span/span_model.py#L195-L205) budgets copy bytes. The archived m3 regression has neither evacuation column. No fitted price for those 3,094 groups follows from these models.
- For each of 233 blocks, the sum of individual stage records, omitting the `ALL` subtotal, equals [checks.tsv](../../../research/distillate/checks.tsv) and the record input of the [frozen i9 prediction](../../../research/distillate/i9/predictions/walk.tsv). That predictor already used the fragmented record count.
- The [instruction floor](../../../research/distillate/i9/predict.py#L63-L87) is 4.857 instructions per record divided by 4 instructions per cycle and 4.9 GHz. Artificially removing 6,188 records would lower the sum of floors by 1.5334 µs per x1. At fixed recorded memory times, every max(memory, instructions) stays memory-bound. The smallest observed cushions are 41.52 and 82.20 µs per block respectively. This control changes a scalar only. A genuinely different copy implementation may change addresses, dependencies and the memory projection. No store surcharge is justified.

## 7. Decision and missing evidence

Preserve old coefficients with the observation version on which they were fitted. For a new idea, compute candidate minus baseline visits using the same route and sites. An anchored comparison can pass $L_{\rm base}+(S_{\rm candidate}-S_{\rm base})$ when the candidate changes the sealed walk, or the corresponding post-edit difference for programme work. This keeps the historical zero point and exposes the intended change. It assumes the marginal unit transfers to those visits. If the candidate alters the frequency or cost of the nested path, explicitly flag that assumption.

To select a replacement calibration, freeze both feature definitions and fitted models, then score them against **another matched set** of per-block settled-walk measurements with both counts, IDs, build, worker conditions and enough affected tails. Independent repetitions of the same workload would assess noise. New source windows would test transfer. To attribute a price specifically to the missed tail, we would also need timings or controlled contrasts resolving that path. To price fragmentation, hold payload and output constant while varying cuts and capture the resulting dependency traces and matched copy timings. This journal performs none of those measurements. The current comparisons do not justify a new regressor, a universal price correction or overwriting existing predictions.

## 8. Reproduce

From the repository root with Python 3.11+, NumPy and assertions enabled, run the following. The calculations used NumPy 2.3.5. Small differences in final printed digits can arise from linear algebra libraries.

```sh
j=docs/journal/2026-12-29-count-calibration
python3 -B "$j/calibration.py" | diff -u "$j/results.txt" -
python3 -B "$j/calibration.py" --ledger | diff -u "$j/holdout.tsv" -
```

The journal includes [m3.tsv](m3.tsv), a derived extract in **integer nanoseconds**, one row per block with CRC and min/median for each of the four build and worker combinations. It comes from [the original evidence archive](https://github.com/lmmx/mibz2/blob/evidence/distillate-i9/run-20261218T105848Z.tar.gz) at measurement pin `1a7072406ed14fab688a126b006f35927ab8941c`. The replay verifies the extract digest and joins its CRCs to the decoder checks. The [VM spelling](../../../research/cost-map/results/stage-times-vm.tsv) and [VM walk](../../../research/distillate/results/walktime-vm.tsv) inputs are read directly. To verify the extract from the raw inputs as well, with the evidence ref fetched, use

```sh
tmp=$(mktemp)
git show origin/evidence:distillate-i9/run-20261218T105848Z.tar.gz > "$tmp"
python3 -B "$j/calibration.py" --bundle "$tmp" | diff -u "$j/results.txt" -
rm "$tmp"
```

The archive SHA-256 is pinned in the script. It reads the four named TSV members, checks 25 observations per block and recomputes the exact extract. No builds, model file writes or timing harnesses are invoked.
