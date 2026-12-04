**U9/U10 is the strongest candidate for a wholesale improvement.** Forward Slot4 with corrected routing is the strongest narrower alternative.

The reason is architectural: both address the cost of decoding across different workloads, rather than simply accelerating an individual operation at the expense of another.

## Candidates ranked by wholesale potential

| Candidate | Potential | Why |
|---|---|---|
| **U9/U10 combined decoder** | High | Combines faster Open decoding, workload-sensitive routing, reduced memory traffic and bounded worker buffers |
| **Forward Slot4 parity rescue** | High | Already demonstrated physical Wikidata gains; subsequently corrected the defects responsible for other workload regressions |
| **Header-routed NonOpen pool** | High | Avoids unnecessary Open construction altogether on unsuitable blocks |
| **Decoupled cycle-tape emission** | Moderate | Removes substantial copying, but increases working-set size |
| **A6b dictionary redesign** | Modest | Replicated improvements, but limited overall impact when isolated |

## Why U9/U10 stands out

Its research measurements show improvements in several dimensions simultaneously.

| Workload or resource | Research outcome |
|---|---:|
| Wikidata throughput | Up to 43% higher |
| Parallel text decoding | 10–20% faster |
| Random data | Faster |
| Records | Broadly comparable |
| Pattern | 6–7× faster |
| Onebyte | 1.4–1.7× faster |
| Peak Wikidata RSS at 12T | 89.5 → 58.4 MiB |

These are cloud research results from [#2499](https://github.com/lmmx/mibz2/pull/2499), not physical confirmation. Runs remain a weaker guard, and the pool liveness and malformed-input handling defects need addressing.

Nevertheless, this is the candidate that comes closest to a **Pareto improvement**: better throughput, lower memory consumption and broad workload coverage together.

I would concentrate the next research effort on making **U9/U10 a production-quality decoder architecture**, retaining its workload-sensitive dispatch and incorporating any independently validated mechanisms from Forward Slot4.

I would not prioritise isolated dictionary or emission micro-optimisations over that objective.
