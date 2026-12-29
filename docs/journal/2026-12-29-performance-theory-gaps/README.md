# Performance theory: what might be missing (29 December 2026)

**Origin: Claude chat, 11:55am, Tuesday 29 December 2026.** Louis asked what theory he might be missing that would make the
performance-interface work on mibz2 and upigz less token-heavy and less trial and error. The answer is filed here as it was
given, followed by what it implies for each project.

| file | what it is |
|---|---|
| [01-response-verbatim.md](01-response-verbatim.md) | the response, verbatim |
| [02-implications-mibz2.md](02-implications-mibz2.md) | what to investigate in mibz2, written afterwards |
| [forecast_shrink.py](forecast_shrink.py) | the arithmetic behind section 1 of the implications |
| [upigz's implications](https://github.com/lmmx/upigz/tree/master/docs/journal/2026-12-29-performance-theory-gaps) | the same for upigz, in its own journal |

**Status: advisory.** No claim, registration, queue entry or production change follows from filing this.

## The question, in short

Performance interfaces have been the most effective tool, because an agent can price an idea before building it, provided the
prices are calibrated. Calibrating them has been ad hoc. Is there a representation of all this, from algebra, type theory,
proof or applied mathematics, that would avoid re-expressing things and finding them out empirically?

## What the verbatim text omits

The chat showed web sources as chips beside the text. They are listed below, and the citation markup is dropped. The words
are unchanged.

## Corrections and additions, found while writing the implications

The response is left as given. These points qualify it.

1. **The shrink factor of 0.73 is for close calls only.** On upigz's four Wikidata chunk-size comparisons, which the fit never
   used, the raw forecasts did not need shrinking (fitted slope 1.08). Shrinking makes three of the four worse.
2. **Two rows of the design table were already measured and stopped.** M2 (sparse patches) and M3c (jump-Φ) lost on their
   registered bars, and M3a beat M1. The response presents the table as a way to have listed them early, and does not say so.
3. **"Switching form per block" is partly explored.** M2b switched when markers died and never fired on two of the corpora.
   Direct decoding after marker death (6A) did qualify.
4. **mibz2's planner accuracy of 0.1 to 0.3 points is for recombined, already priced operations.** Forecasts for new
   operations ran 30 to 150% optimistic
   ([calibration record](../../../research/cost-map/calibration-record-2026-12-20.md)).
5. **The Lean criticism is of upigz's research branch, not of mibz2.** mibz2's `elimToWidth` counts as it recurses on
   `WordIET.step`, so its costs are tied to the algorithm it proves.

## Sources

Ordering and calibration:

- Ho et al., [Ordinal optimisation and simulation](https://doi.org/10.1057/palgrave.jors.2600906) (2000)
- Brynjarsdóttir and O'Hagan, [Learning about physical parameters: the importance of model discrepancy](https://tonyohagan.co.uk/academic/abs/simmach.html) (2014)
- [Bayesian Calibration of Computer Experiments and Extrapolation](https://arxiv.org/pdf/2611.29567), which states that result
- Poloczek, Wang and Frazier, [Multi-Information Source Optimization](https://arxiv.org/abs/1603.00389) (2017)

Representation and derivation:

- Grodin, Niu, Sterling and Harper, [Decalf](https://arxiv.org/abs/2307.05938) (2024)
- Danvy and Nielsen, [Defunctionalization at Work](https://www.cs.tufts.edu/~nr/cs257/archive/olivier-danvy/defunc.pdf) (2001)
- Morita et al., [Automatic Inversion Generates Divide-and-Conquer Parallel Programs](https://bohrium.dp.tech/paper/arxiv/56d8b548dabfae2eee03380a) (2007)
- Mytkowicz, Musuvathi and Schulte, [Data-Parallel Finite-State Machines](https://www.microsoft.com/en-us/research/publication/data-parallel-finite-state-machines/) (2014)

Bounds and agents:

- Hari et al., [Improving Efficiency of GPU Kernel Optimization Agents using a DSL and Speed-of-Light Guidance](https://arxiv.org/abs/2603.29010) (2026)
- Redko et al., [Prior Knowledge or Search?](https://arxiv.org/abs/2605.19782) (2026)
- Huang et al., [Orojenesis](https://timeloop.csail.mit.edu/orojenesis) (2024)

The two agent papers were read through a summary of most of each paper, not in full.

## The companion entry

A separate ChatGPT chat answered the same question at the same time, and is filed in
[2026-12-29-performance-interfaces](../2026-12-29-performance-interfaces/README.md). Neither was written with sight of the
other. They fit together: that one asks which facts the interface must keep to tell two kernels apart, and this one asks how
to turn whatever it keeps into a calibrated decision. Its held-out replay and the forecast ledger proposed here would draw on
the same records, so they are better done as one investigation.
