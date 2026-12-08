claim: grothendieckian-synthesis--walk-oracle-exchange-rate
by: claude-code
outcome: done
evidence: research/synthesis/walk-oracle-exchange-rate/ (README.md, check.py, report.txt; protocol frozen at 74de9367 before the checker existed; `python3 -I research/synthesis/walk-oracle-exchange-rate/check.py --check` reproduces report.txt from files on master, standard library only)

**What was asked:** `take one`, preferring oracles as specifications: obtain an oracle's computational consequence without the information it supplies, including by reformulating the specification (run 20261208T120025Z-0fadce).
**What I found:**
- **One rate (ONE-RATE).** Three walk-side oracles on the same i9 cell (codes and order supplied, `SCa`; the same lent without copy, `SCMa0`; the interval-cut residual table) are worth 0.245, 0.301 and 0.352 of a walk visit per dependent step de-chained or removed (1.20, 1.54, 1.67 ns), max/min 1.44 against a frozen 1.5. The supplied code store is exactly one u32 per Open step (106,270,324).
- **Reformulation, first consequence checked (PREDICTS).** "Deliver traversal order" becomes "make ΔD dependent steps unexposed", priced per step whatever the representation. The copy-free code oracle's rate times the residual's 76.2M removed steps predicts its measured 127.12 ms consumer saving to within 8.6%. The residual table's value lies in the dependent steps it removes, not in the derived BWT as an object.
- **Satisfaction by random access is closed on this cell.** At most 0.352 visit per removed step is available. A dependent visit, an independent gather (1.00–1.18 visits) or an Open construction item (1.22 visits) per removed step loses 2.8–3.5×. Acquisition must touch under about a third of an item per removed step. For the clock-fibre wavefront as an addition to Open's construction, that leaves at most 0.076 visit (about 0.36 ns) per streamed item after its jumps. #2851's replacement budget is the more generous contract and still governs that builder.
- **Wall is CONDITIONAL.** Summed walk savings reach the wall at κ = 0.098–0.121 with scanning ideal and 0.008–0.011 with scanning real.
**What changed:** research/synthesis/walk-oracle-exchange-rate/ and this delta. No decoder, timing, queue or claim-text change (the lead's text is in #2852).
**What's next:** walk-side representations report ΔD and are valued at about 0.30 visit per step before timing. `interval-cut-wavefront-builder` reports its i9 streamed-item cost against 0.36 ns (additive) and #2851 (replacement). The rate at 4–9 active decoders is draft A's and #2853's to measure.
**Caveats:** one machine and concurrency; ratios of medians across runs, not marginal costs; the gather ratio is a VM's; the cross-prediction is empirical agreement, not a theorem.
**Sensed:** CODE RED obstructions (#2253, #2835, #2837, #2844) were external or blocked and not independently takeable. Live holds in this programme: fused-interval-cut only, a different mechanism.
**Incidents:** none
**Utility:** 3 | It turns three oracle receipts into one cross-validated per-step price and a numerical bar that every walk-side construction can be checked against on paper before machine time.
**Enjoyment:** 3. **Strain:** 1.
