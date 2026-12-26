# Does the extra kernel charge travel with the destination?

26 December 2026. The [old i9 page study](../../../docs/journal/2026-12-23-contended-first-touch.md)
found an unexplained 239 million kernel cycles above its microbenchmark
price times all faults, roughly 49 worker-ms. It could not observe
whether a kept buffer would change that residual. [Another experiment](LIFETIME.md)
at the **same 0.5.35 source** did keep a buffer, reporting process
usage around separate calls. On ×4 the repeats saved about 23 ms of
system CPU per place and cost 8–9 ms of user CPU. Both studies
predate this analysis, as do the individual contrasts. Searches
through `a60552acc` included `kernel residual`, `user CPU per page`,
`paid back`, `difference-in-differences`, `4.9 ms`,
`system CPU fell`, `paced premium` and `retained destination`.
The stopped entries for page requests stand. No new decoder,
destination contract, page policies or hardware runs.

## Pay for the same thing in the same units

First use the seven time-only trials from each [paced control](PACED.md).
Use the same **process usage** clock throughout, distinct from perf
cycles or a worker-only sum. For each width W and matched repetition
take fresh less populated. F = minor faults, K = system CPU,
U = user CPU, S = elapsed pacing sum, H = W T − K − U, T = wall.
Work in worker-ms, retaining signed H. Instantaneous spin preemption
may move time between the last two terms. Form three fixed rates

    k = mean ΔK / mean ΔF
    u = mean Δ(U−S) / mean ΔF
    h = mean ΔH / mean ΔF

Their sum must recover the mean differential of W T − S per fault.
Primary reference is the one shared allocation, paced, ten workers.
Check all six widths and both mappings and rates. Include the range
of the seven individual k values as a sensitivity test. These are
control prices. No causal identification of a page handler's time.

## Apply only as an accounting test

Use the [original repeated-call study](../../whole-output-provisioning/r3/README.md).
Verify both archives and scorers. Preserve all paired rounds, 12 default,
8 JCC32. Compare fresh minus kept, (0,B) and (SW,BSW), on ×4
and the separate 1,200-block prefix. B denotes the old destination,
S scratch and W workers **in these labels only**. No extra spin
inside these calls. Report the first-call contrast, the within-round
mean over calls 2–6 and the difference of these two contrasts.
The first calls all start fresh. The first-call comparison also
includes lifetime and dispatch differences like skipping shrink.
Do not include the eventual free. No assumed pairing between studies.

For each arm compute residual K − k F in worker-ms. For a pair,
subtract the residuals and likewise form ΔU − u ΔF and ΔH − h ΔF.
They must add exactly to the cost remaining above the control's
total price. Use means and round-paired descriptive 95% t intervals,
with the micro rates held fixed. Report residuals at the control
price endpoints and their sign. Also price the original seven
in situ ten-worker calls with the same k. This does not reproduce
the 49 worker-ms counter estimate, or transport a decoder
comparison to the micro. Do not mix the units. Show the price at
which the excess system CPU in the decoder contrast vanishes.

## Forecast and interpretation

1. Expect k at the primary control between 0.80 and 1.00 µs,
   u between −0.35 and −0.12 µs, with total 0.55–0.70 µs per
   differential fault. Expect +35 to +70 worker-ms of residual K
   on average back in the real time-only ten-worker calls.
2. On all four ×4 repeat comparisons, predict the destination
   contrast reduces residual K by 30–65 worker-ms. Expect a
   positive conditional paired lower endpoint and positive means
   at **every** measured k from the primary control. Predict that
   more than half of the base residual falls with B. On the
   distinct file test the sign and majority as well.
3. For ×4 expect ΔU − u ΔF < 0, and it offsets at least 40% of
   the change in residual K, leaving under 3.5 ms per place
   above the control in total absolute wall difference. Test on
   both scratch and worker policies in both layouts. Inspect the
   distinct file without fitting to it.
4. Expect |first-call residual K contrast| < 10 worker-ms and
   a positive repeat-minus-first residual K difference in all
   eight cells. This is a negative control for comparing fresh
   against fresh. If it fails, keep the mismatch and avoid a
   strong destination interpretation.

Both sets of clocks bracket the call imperfectly. Warm storage
can affect cache state, which thread writes, the cost of subsequent
faults, previous cleanup and the user/kernel classification.
An association would rule out treating this residue as a separate
fixed debit **at this price**. It cannot prove its cause or how
much a fresh caller could recover.
