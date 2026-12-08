# Permutation research programme — economic progress report

1 December 2026 · evidence through synthesis 62 (22:35 GMT), repository snapshot `e62278da5be619d88c8bd4287d8cc57ea5a499a9`.

Owner-requested preservation of the detailed economic progress discussion, including the economic-feasibility diagram. The owner specifically liked the depiction of the new product's better prospects for break-even. This is a journal assessment and figure specification, not a new experiment, registered adoption decision, catalogue price, launch instruction or change to the research claims.

## Headline

The programme has substantially reduced the cost of constructing and consuming alternative permutations, but **no alternative permutation product in this programme has yet demonstrated an economical replacement for the existing decoder's permutation algorithm.**

The first major period of online constructor golf reduced a measured 145.1% excess cost to 61.9% in a directly comparable run. The latest native four-lane BandBipartite v9 implementation is 36.3% slower than its corresponding conventional control (354.245 versus 259.962 ms). That is an indicative experimental result, not a shipped speedup.

The most important development is that we now have evidence for a different construction target with much more favourable potential economics. The trigram first-return product has a substantially larger measured consumption saving than the BandBipartite product, but its economical online construction cost is still unknown. The new approach cannot yet be assigned a percentage completion towards profitability.

## 1. What exactly have we been optimising?

There are two principal approaches under investigation.

| | BandBipartite | Trigram first-return map |
|---|---|---|
| Full description | Band-space disjoint-class contraction | Single-interval trigram-anchored labelled first-return permutation |
| Principle | Contract adjacent permutation edges carrying reusable words | Select a contiguous interval of BWT rotations sharing a three-character prefix (and include the original pointer), and construct return edges between anchors |
| Construction | Measured online | Economical online construction not yet demonstrated |
| Development history | Nine numbered constructor versions | Three successive consumer investigations |
| Economic position | Quantified deficit | Unquantified total cost |

**Versions 1–9 refer specifically to the experimental BandBipartite constructor**, not mibz2 releases, and not successive versions of the entire permutation research programme. Its sampled single-round product is within the F1a envelope, not the original multi-round RePair F1a witness. The two approaches produce different permutation representations. Their construction and consumption timings cannot simply be interchanged.

## 2. BandBipartite: progress through iterative optimisation

The original BandBipartite constructor was developed on 30 November. Its objective was to construct a contracted permutation directly from band information, avoiding materialising and then chasing the conventional full row graph. Its nine implementations are:

| Constructor | Principal change |
|---|---|
| BandBipartite v1 | Initial band-space construction |
| BandBipartite v2 | Compact tables and sequential edge wiring |
| BandBipartite v3 | Interval replay |
| BandBipartite v4 | Bipartite wiring |
| BandBipartite v5 | Packed rank and wiring |
| BandBipartite v6 | Sampled cut and direct elimination |
| BandBipartite v7 | Coarser destination directory (32 to 128 rows) — unsuccessful |
| BandBipartite v8 | Transposed elimination and fused wiring |
| BandBipartite v9 | Bitmask elimination and pre-shifted wiring |

These are successive candidate mechanisms, not nine accepted records. In particular, v3 did not establish a record, v6's strict registered rule was subsequently independently refuted, v7 was a scoped STOP, v8 established the new cross-build constructor record, and v9 improved the native cell without meeting the cross-build conjunctive gate. All frozen verdicts stand.

### The first major period of economic improvement

Versions 2–6 were measured together in the same experimental session, giving a directly comparable view of economic progress. The numbers are medians of online construction plus actual emission (C+E), not just constructor time.

![BandBipartite versions 2–6: measured total time against the conventional break-even line](2026-12-01-permutation-economic-progress-bandbipartite.svg)

Baseline x86-64 compilation; cold-cache Haswell VM; 116 held-out Wikidata blocks (104,398,845 decoded bytes); seven interleaved repeats. The conventional single-lane forward control was 255.62 ms.

| BandBipartite version (LitOnly arm) | Total time (ms) | Excess (ms) | Excess over control |
|---|---:|---:|---:|
| v2 | 626.60 | 370.98 | +145.1% |
| v3 | 530.18 | 274.56 | +107.4% |
| v4 | 491.98 | 236.36 | +92.5% |
| v5 | 476.44 | 220.82 | +86.4% |
| v6 | 413.87 | 158.25 | +61.9% |

Between versions 2 and 6, we eliminated **212.73 ms of the original 370.98 ms economic deficit**, or 57.3% of the distance to break-even, in one directly comparable benchmark. These are cost observations, not a revision of any frozen verdict. Version 6's sampled cut changes the exact product modestly relative to v2–v5; the operation remains exact reconstruction. The v1 compact arm in the first receipt cost 805.30 ms versus its 268.29 ms baseline cold control (a different arm and session), so it is not joined to this chart.

[Primary receipt: BandBipartite v6](../../frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v6-sampled-cut-direct-elim.md).

### Subsequent progress: versions 7–9

BandBipartite v7 attempted to reduce construction cost by using a coarser destination directory. It failed its acceptance criteria and did not establish a new record. It ran on a different cloud CPU and toolchain; its absolute timings should not be joined to the Haswell series. Versions 8 and 9 subsequently attacked the remaining elimination and wiring costs.

Version 9's own experiment remeasured v8 and v9 together, allowing a matched comparison. These are cold/EVICT64 single-lane LitOnly construction-and-emission medians, with each compilation mode using its own conventional single-lane control.

| Compilation | Conventional control (ms) | BandBipartite v8 (ms) | BandBipartite v9 (ms) | v9 deficit |
|---|---:|---:|---:|---:|
| Baseline x86-64 | 262.16 | 398.10 | 394.41 | +50.4% |
| Native CPU-optimised | 265.89 | 381.09 | 352.26 | +32.5% |

The native implementation is significantly improved, but the portable baseline implementation made very little further progress. Consequently v9 failed its cross-build acceptance criteria. **BandBipartite v8 remains the formal cross-build constructor record.**

[Primary receipt: BandBipartite v9](../../frontier/atlas/constructors/2026-12-01-band-bipartite-v9-bitmask-elim-preshifted-wire.md) ([#2102](https://github.com/lmmx/mibz2/pull/2102)).

## 3. How much further does BandBipartite have to go?

Taking the four-lane version of BandBipartite v9 (`v9_B4_lit_only_4l`) and comparing it with the corresponding conventional four-lane algorithm (`ctrl_fwd_4lane`):

| Economic measurement (cold / EVICT64) | Baseline | Native |
|---|---:|---:|
| Conventional total cost (ms) | 256.696 | 259.962 |
| BandBipartite v9 total cost (ms) | 402.853 | 354.245 |
| Remaining total-cost deficit (ms) | 146.158 | 94.283 |
| Further total-cost reduction needed | 36.3% | 26.6% |
| Additional construction expenditure (ms) | 152.465 | 105.375 |
| Consumption saving (ms) | 7.146 | 11.705 |
| Additional construction expenditure recovered | 4.7% | 11.1% |
| Additional construction expenditure / consumption saving | 21.34× | 9.00× |

The deficit is not the only important measurement. We must understand how much the alternative product actually earns back after construction. BandBipartite's particular permutation product does not currently save enough during consumption to justify its expensive construction. Even after nine constructor iterations, the extra construction expenditure exceeds its consumption saving by a factor of nine on native compilation and 21 on baseline compilation.

At unchanged consumption value, this would require eliminating about 89% (native) or 95% (baseline) of the extra construction expenditure merely to break even. This is not a proof that the whole BandBipartite family is incapable of a profitable implementation; it is the economics of the measured contract and mechanism. It is a much stronger reason to reconsider the underlying product than merely observing that the current implementation is slow.

The table's C+E entries are medians of per-repeat sums. The additional construction expenditure and consumption savings are differences of phase medians. They do not algebraically reproduce the total-median deficit exactly, and must not be silently substituted for it.

## 4. The new alternative: trigram-anchored first-return permutations

The distinctive contribution of the permutation research programme is that we are not obliged to continue optimising BandBipartite.

We have identified a different mathematical product, constructed around a contiguous trigram interval rather than the adjacent-word contractions employed by BandBipartite. Its principal economic advantage is that it saves considerably more time during consumption, which potentially gives its constructor a much larger budget within which to operate.

| Cold-cache consumer saving relative to the respective reference | Baseline (ms) | Native (ms) |
|---|---:|---:|
| BandBipartite v9, four-lane | 7.146 | 11.705 |
| Trigram FlatSpan C32, single-lane, prebuilt | 97.692 | 90.760 |
| Ratio of indicative headroom | 13.67× | 7.75× |

Previously, we were trying to invent a constructor whose additional expenditure could be recovered through approximately 7–12 ms of savings. The alternative product potentially allows approximately 91–98 ms of additional expenditure. **The actual online construction expenditure for the trigram product has not yet been established.**

The latter is a prebuilt consumer experiment with a separate standalone reference, not the shipped decoder's current matched E0. The comparison is an indication of why a change of target is worth pursuing, not a price or proof of superiority. It does not license adding the BandBipartite construction times to the trigram consumption times. The trigram family also has a scoped dense-corpus transcript-wall obstruction: the selected single-interval products failed their compactness requirements on all 34 tested dense non-Open blocks. Its current opportunity is in the Open regime, not universal decoder replacement.

## 5. The economic frontier: where the new product must land

Let C0 and E0 be the conventional online construction and emission costs, and C and E the corresponding actual candidate costs. Define additional construction cost x = C − C0 and consumption saving y = E0 − E. For an additive diagnostic with matched measurements,

    candidate excess = (C + E) − (C0 + E0) = x − y

Break-even is y = x. A strictly economical product has y > x; if a required gain g is imposed, the boundary becomes y >= x + g. An actual production decision additionally requires all relevant correctness, memory, workload, concurrency and release gates.

![Permutation economic feasibility: measured BandBipartite position versus conditional trigram opportunity](2026-12-01-permutation-economic-progress-feasibility.svg)

This is the most precise representation of where the research stands. We know where BandBipartite lies. We know the indicative consumption value of the trigram product. **We do not yet know its horizontal coordinate.** Establishing that coordinate is the next decisive experimental result.

### Recreating the figure

The owner's preferred depiction is an economic feasibility plane, with additional online construction cost in milliseconds on the horizontal axis and consumption savings in milliseconds on the vertical axis. It is not a time-series forecast or a scatter plot of many completed experiments.

Use a linear x-axis spanning 0–160 ms and a linear y-axis spanning 0–140 ms with equal physical scale per millisecond. Draw a dashed green diagonal y=x, shading the region above it green and the region below it muted red. Use a solid red point for the measured native cold four-lane BandBipartite v9 at (105.375, 11.705). Use a teal dashed horizontal line at y=90.760 for the native cold trigram FlatSpan C32 prebuilt consumer opportunity, with no measured x coordinate. The hollow diamond at (90.760, 90.760) denotes a *conditional break-even ceiling only*, not a measured result. Label the actual measurement and unknown coordinate distinctly. The figure deliberately uses only the nonnegative x quadrant; a constructor cheaper than the control would lie to its left and is not excluded by the mathematical criterion.

The recreated SVG corrects the original chat depiction's offset shaded regions so that they coincide with the diagonal. It preserves the visual concept the owner liked and distinguishes the hypothetical intersection from a measured point. A second SVG preserves the directly comparable v2–v6 trajectory. Both are data-driven static vector figures; neither is new timing evidence.

Native values used by the figure:

| Series | Additional online construction cost (ms) | Consumption saving (ms) |
|---|---:|---:|
| BandBipartite v9, measured | 105.375 | 11.705 |
| Trigram FlatSpan C32, conditional prebuilt | unknown | 90.760 |
| Conditional trigram break-even threshold | 90.760 (ceiling, not observed) | 90.760 |

Use the immutable synthesis 62 source at commit `e8672bc63be6afdbdac501859294677e0187953b`, path `docs/notebook/2026-12-01-synthesis-sixty-second-pass/summary.json`, specifically the `cross_experiment_headroom` entries. No fitted or interpolated online constructor cost is drawn for the trigram.

## 6. How this differs from the previous iterative approach

The distinction is not that we have abandoned iterative optimisation. Indeed, the numbered BandBipartite series was developed within the new research programme. The distinction is **what we permit ourselves to optimise**.

Previously, we predominantly improved the existing implementation, retaining its computational structure. With BandBipartite, we began constructing an alternative computational structure and optimising that instead. The broader permutation programme now permits us to reconsider the structure being constructed when its economics prove unfavourable.

| Research stage | Principal objective | Economic result |
|---|---|---|
| Earlier decoder optimisation | Improve the conventional algorithm | Shipped performance gains |
| BandBipartite constructor golf | Make an alternative permutation cheaper to construct | Substantial reduction in deficit, still uneconomical |
| Trigram permutation research | Identify an alternative with greater inherent consumption value | More favourable prospective construction budget |
| Next milestone | Construct and consume the trigram product online | Not yet measured |

The latest independent synthesis ([#2123](https://github.com/lmmx/mibz2/pull/2123)) explicitly recommends pivoting beyond further BandBipartite micro-optimisations towards direct construction of the trigram product from upstream Runs. The owner previously proposed independent interior landmarks and certified run/band fragments as candidate routes; the [research lead in #2065](https://github.com/lmmx/mibz2/pull/2065) should be read in conjunction with this economic assessment. Neither the synthesis nor this journal establishes that route's cost or mandates a particular implementation.

## 7. Overall verdict

Measured relative deficits (each against its own conventional single-lane control):

| BandBipartite observation | Relative excess |
|---|---:|
| Initial baseline, v2 (v6 benchmark session) | +145.1% |
| Intermediate baseline, v6 (same session) | +61.9% |
| Baseline, v8 (v9 benchmark session) | +51.9% |
| Latest baseline, v9 (same session as v8) | +50.4% |
| Latest native, v9 (native v9 benchmark session) | +32.5% |

The baseline observations suggest approximately two-thirds of the original relative economic deficit has disappeared (145.1% to 50.4%). This last comparison spans different sessions; only the v2–v6 comparison and each v8–v9 within-build comparison are directly matched. The latest four-lane native case is +36.3%, not +32.5% (the latter is single-lane). V8, not v9, is the formal cross-build record.

This is meaningful progress, but the remaining deficit, together with the limited consumption advantage of the BandBipartite product, suggests pursuing this particular algorithm indefinitely may not be the best route. The new programme has produced a credible alternative with substantially more favourable potential economics.

**We have moved from optimising an expensive alternative towards identifying an intrinsically more promising one. We have not yet moved from uneconomical to economical.**

The outstanding evidence is a fully charged online construction-and-consumption benchmark of the trigram permutation against the matched conventional algorithm. That would include interval selection, preprocessing, construction, all coordinate mappings, word materialisation, scratch, validation costs where applicable, and actual emission; then matched current decoder valuation and a composed production validation if justified. Until that result arrives, do not assign a percentage completion towards profitability to the new approach.

All quoted timings concern the permutation construction and emission subsystem on experimental cloud machines, not full production decoder wall time on the physical i9. No projected release speedup is claimed. The frozen research verdicts, ownership and admission boundaries remain unchanged.

## Primary sources and further reading

- [Persistent mathematical research programme](2026-11-30-permutation-research-programme.md).
- [Initial BandBipartite v1–v2 receipt](../../frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md).
- [BandBipartite v3 — interval replay](../../frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v3-interval-replay.md).
- [BandBipartite v4 — bipartite wiring](../../frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v4-bipartite-wiring.md).
- [BandBipartite v5 — packed rank and wiring](../../frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v5-packed-rank-wiring.md).
- [BandBipartite v6 — sampled cut and direct elimination](../../frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v6-sampled-cut-direct-elim.md).
- [BandBipartite v7 — coarse directory STOP](../../frontier/atlas/constructors/2026-12-01-band-bipartite-v7-coarse-directory.md).
- [BandBipartite v8 — transposed elimination and fused wiring](../../frontier/atlas/constructors/2026-12-01-band-bipartite-v8-transposed-elim-fused-wire.md).
- [BandBipartite v9 — bitmask elimination and pre-shifted wiring](../../frontier/atlas/constructors/2026-12-01-band-bipartite-v9-bitmask-elim-preshifted-wire.md).
- [Trigram consumer witnesses](../../frontier/atlas/products/2026-12-01-return-band-consumer-witness.md), [four-lane diagnosis](../../frontier/atlas/products/2026-12-01-kgram-4lane-consumer-diagnosis.md), [FlatSpan C32 frontier](../../frontier/atlas/products/2026-12-01-kgram-flat-frontier.md).
- [Synthesis 61](../../frontier/deltas/2026-12-01-synthesise-61.md) and [synthesis 62, pinned numerical summary](https://github.com/lmmx/mibz2/blob/e8672bc63be6afdbdac501859294677e0187953b/docs/notebook/2026-12-01-synthesis-sixty-second-pass/summary.json).
