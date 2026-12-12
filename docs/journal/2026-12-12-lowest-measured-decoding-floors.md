# mibz2 — Report on the lowest measured decoding floors

*12 December 2026 · ChatGPT report, recorded at the owner's request. Interactive chat visualisations are transcribed into static Markdown; the prose is preserved.*

I've traced the ideal-parts experiments, the December 7 oracle-composition campaign and the December 8 fully paid decoder comparisons in the repository.

The important discovery is that **there are several different floors**, representing different amounts of real decoding work. The lowest numerical result is approximately 5 ms, but the most meaningful result for your current mathematical research is the 62–78 ms region.

All the main measurements below concern the physical i9-10900K and the pinned Wikidata ×4 workload of 838,800,784 decoded bytes, unless otherwise stated.

| | Result | |
|---|---:|---|
| Lowest plumbing residual | **5.16 ms** | Decoding and output delivery idealised |
| Lowest composed oracle in December campaign | **62.19 ms** | 13.49 GB/s equivalent |
| Production-faithful MTF oracle floor | **78.39 ms** | 10.70 GB/s equivalent |
| Fully paid research baseline | **151.92 ms** | 5.52 GB/s |
| Target | **83.88 ms · 10 GB/s** | |

The 62.19 and 78.39 ms results are especially significant because they demonstrate that substantial parts of the real decoder can operate within the desired performance regime, **provided certain expensive information is already available**.

The unresolved problem is how to acquire that information economically — or, as your current mathematical programme seeks to do, how to obtain its consequences without explicitly acquiring it at all.

## 1. The complete performance landscape

| | Wall time | |
|---|---:|---|
| Plumbing only | 5.16 ms | Diagnostic residual |
| Everything ideal except spelling | 40.55 ms | Diagnostic residual |
| Composed oracle · MTF/RLE2 supplied | 62.19 ms | Partial oracle |
| Faithful oracle · MTF/RLE2 real | 78.39 ms | Partial oracle |
| Real scanning · idealised pool | 98.74 ms | Partial oracle |
| Real serial scanning · idealised construction | 149.87 ms | Partial oracle |
| Fully paid v0.5.24 pool | 151.92 ms | Fully paid |
| v0.5.24 shipped control | 160.01 ms | Fully paid |

*83.88 ms target*

*Measurements from different experimental campaigns and builds. Not a single paired comparison or an additive decomposition.*

## 2. The absolute diagnostic floor: 5.16 ms

On November 26, the zero-copy ideal-parts investigation performed 648 decodes on the physical workstation.

It measured the residual cost of the decoder when its computational stages were made ideal, including removing spelling and discarding delivered bytes.

| Workers | All computational parts ideal |
|---:|---:|
| 1 | 5.69 ms |
| 6 | 5.32 ms |
| 7 | **5.16 ms** |
| 8 | 5.22 ms |
| 9 | 5.29 ms |
| 10 | 5.38 ms |

The original hypothesis was that the pipeline infrastructure itself might impose a significant cost. Instead, the investigation found that queues, handovers and coordination were comparatively cheap.

This effectively ruled out ordinary pipeline plumbing as the main source of the breakthrough you need.

It also established that the spelling of words into bytes was a considerable cost that the original emission oracle had not removed.

| | |
|---|---:|
| Spelling contribution · 1 worker | 298.24 ms |
| Spelling contribution · 8 workers | 37.15 ms |
| Spelling contribution · 10 workers | 35.17 ms |
| Historical serial delivery copy | 47–49 ms |

This is particularly relevant to your current shared-spelling and direct-emission swarm. There was already evidence in November that spelling itself, independently of discovering the route, was expensive.

**Source:** [The zero-copy floor: what's left when every part is free](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/README.md), [original numerical table](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/zero-copy-floor.tsv).

The 5.16 ms result is a diagnostic residual, not an attainable fully paid decoding time or a universal physical lower bound.

## 3. The first major crossing: 64.74 ms

The most consequential floor discovery occurred on the night of December 6–7, through the composition of multiple ideal parts.

Initially, the combination was unsuccessful:

| Supplied information | Wall time |
|---|---:|
| Scanning and construction | 107.88 ms |
| Also walk codes and segment order | 97.05 ms |
| Instead MTF/RLE2 | 88.89 ms |
| Both improvements combined | 113.14 ms |

The joint improvement actually made the decoder slower.

The researchers then discovered that the combined arm was performing a **425 MB scratch copy that its consumer never read**.

Removing that copy changed the outcome.

*Matched no-copy experiment · December 7*

| | Wall time | Measured DRAM traffic per decode |
|---|---:|---:|
| Ideal MTF/RLE2 | 89.86 ms | 1.612 GB |
| Combined oracle, retaining scratch copy | 89.23 ms | 2.477 GB |
| **Combined oracle, eliminating scratch copy** | **64.74 ms** | 1.097 GB |

All 12 rounds of the copy-free arm crossed the 10 GB/s threshold, with measured times between 61.9 and 68.1 ms.

This was not a production decoder improvement. It was a demonstration that the right combination of representations could make the remaining decoding operations extremely fast.

**Source:** [Original composition experiment](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/oracle-crossing-composition/findings.tsv) and [copy-free composition results](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/oracle-crossing-composition/nocopy/findings.tsv).

## 4. The lowest useful composed floor: 62.19 ms

The subsequent faithful-lending experiment produced the lowest composed-oracle median I found in this campaign.

*Oracle arm SCMa0L · December 7 · recipe pin 4203df92*

| | |
|---|---:|
| Median elapsed time | **62.19 ms** |
| Equivalent throughput | 13.49 GB/s |
| Headroom below target | 21.69 ms |
| Measured DRAM traffic | 0.997 GB |

**12 of 12 rounds below 83.88 ms**

What exactly was supplied for free, and what remained real?

| Computational obligation | Status |
|---|---|
| Huffman scanning | Supplied |
| MTF/RLE2 | Supplied |
| Open construction | Supplied |
| Discovery of walk codes and order | Supplied |
| Reading supplied representations | Paid |
| Spelling and byte expansion | Paid |
| RLE1 | Paid |
| CRC | Paid |
| Ordered delivery | Paid, by lending |
| Consumer reading every delivered byte | Paid |
| Unnecessary scratch copy | Eliminated |

The resulting output was checked against libbzip2.

This floor tells us that **the back end of decompression, when provided with the necessary information in a sufficiently economical form, can already operate substantially above 10 GB/s**.

It does not tell us that the remaining information can be constructed within the available 21.69 ms.

**Source:** [Faithful lending experiment registration](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/oracle-crossing-composition/faithful/README.md) and [physical findings](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/oracle-crossing-composition/faithful/findings.tsv).

---

## 5. Restoring real work: the ladder back to the decoder

This is arguably the most important part of the report.

The researchers attempted to restore the idealised operations incrementally, establishing where the crossing was lost.

~~~mermaid
flowchart TD
    A["62.19 milliseconds · Composed oracle<br/>Scanning, construction, MTF/RLE2, codes and order supplied"]
    A -->|+16.20 ms| B["78.39 milliseconds · Restore MTF/RLE2<br/>Production-faithful run formation; unnecessary research count removed"]
    B -->|+71.48 ms across runs| C["149.87 milliseconds · Restore serial scanning<br/>Construction, codes and order still supplied"]
    C -->|−50 ms approximately| D["99.97 milliseconds · Parallelise scanning<br/>Whole-block pool, nine workers; construction and traversal still supplied"]
~~~

*Historical progression across experiments, not a single paired cost decomposition.*

### The 78.39 ms floor

The faithful oracle restored real MTF/RLE2 and removed a research-only per-byte counting pass that production does not require.

It still crossed the target in every round.

But its headroom was now only **5.49 ms**.

This was insufficient to restore scanning, construction and traversal using their existing computational formulations.

### The 99.97 ms pool

Dissolving the serial scanner into a whole-block pool recovered approximately 70% of the cost of restoring scanning.

However, the resulting partially idealised decoder remained approximately 16 ms above target.

The pool also incurred substantially greater memory traffic and per-block work, despite using the same decoding kernel at the same effective processor frequency.

**Sources:** [Real-scanner restoration](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/oracle-crossing-composition/realscan/findings.tsv), [whole-block pooling](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/oracle-crossing-composition/pool/findings.tsv), [eight-versus-nine-worker investigation](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/oracle-crossing-composition/pool8/findings.tsv).

## 6. The fully paid comparison reveals the real gap

On December 8, a particularly important experiment compared the partially idealised architectures with their fully real equivalents.

*Matched December 8 experiment · research pin*

| | Wall time | DRAM traffic |
|---|---:|---:|
| Stream · idealised | 79.26 ms | 1.333 GB |
| Pool · idealised, real scanning | 98.74 ms | 2.572 GB |
| Stream · fully paid | 162.65 ms | 1.439 GB |
| Pool · fully paid | 159.82 ms | 2.491 GB |

**Restoring construction, codes and order in the pool: +60.66 ms**

*Paired mean difference · 95% interval 59.09–62.22 ms*

This establishes how misleading the approximately 16 ms pool gap can be if regarded as the remaining distance to a real 10 GB/s decoder.

On the matched research build, restoring construction and traversal information adds another 60.66 ms.

The same campaign also tested the newer v0.5.24 release:

| Fully paid configuration | Wall | Throughput |
|---|---:|---:|
| Shipped stream decoder | 160.01 ms | 5.24 GB/s |
| Stream with lent output | 157.53 ms | 5.32 GB/s |
| Whole-block pool with lent output | **151.92 ms** | **5.52 GB/s** |

The best fully paid cell from this campaign still requires a reduction of 68.04 ms.

**Source:** [Fully paid pool experimental contract](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/fully-paid-pool-x4/README.md), [complete matched findings](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/fully-paid-pool-x4/findings.tsv).

---

## 7. The physical output floor could be considerably lower

There is another important experiment that deserves attention, particularly in light of the Persistent researchers' work on direct span emission.

On December 7, the project measured the workstation's sustainable bandwidth by access type.

*Measured i9 bandwidth calibration*

| | Bandwidth |
|---|---:|
| Ordinary stores | 16.10 GB/s |
| Non-temporal stores | 37.68 GB/s |
| Streaming reads | 32.95 GB/s |
| Random reads · 32 chains/thread | 22.79 GB/s |

For writing the full 838.8 MB of decoded output, these bandwidth measurements imply:

| Ordinary stores | Non-temporal stores |
|---:|---:|
| 52.0 ms | **22.3 ms** |

That is a **29.7 ms difference** in isolated output-write time estimates.

These are derived from machine calibration, not complete decoder timings. They assume the machine is devoted to that operation, and non-temporal stores could introduce disadvantages when the output is immediately consumed or reused.

Nevertheless, the result suggests that there may be a significantly lower output cost regime than the one represented by the existing oracle.

The streaming-read calibration also establishes a useful reference budget: at 32.95 GB/s, an 83.88 ms window accommodates approximately 2.76 GB of streaming reads. Older all-real decoder measurements showed about 3 GB of total DRAM traffic, although mixed reads and writes cannot be priced as pure streaming reads.

**Source:** [i9 bandwidth budget findings](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/i9-bandwidth-budget/findings.tsv) and [research interpretation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-07-i9-bandwidth-budget-result.md).

## 8. What this means for the new mathematical research

I would not necessarily ask the new mathematical constructions to preserve the 78.39 ms floor.

I would ask whether they can establish an **entirely different, lower floor**.

The existing oracle provides the current decoder with information in forms that are compatible with much of the existing decoding machinery. Even its supplied-code consumer must perform substantial spelling, expansion and output work.

But the recent investigations are trying to invent representations that may change precisely those operations.

**Available headroom at alternative hypothetical floors**

| Measured or hypothetical evaluation floor | Floor | Remaining elapsed-time margin to 10 GB/s |
|---|---:|---:|
| Faithful oracle | 78.39 ms | 5.49 ms |
| Best composed oracle | 62.19 ms | 21.69 ms |
| Hypothetical 50 ms | 50.00 ms | 33.88 ms |
| Hypothetical 40 ms | 40.00 ms | 43.88 ms |

*This margin is not an additive construction budget in a parallel decoder. It illustrates the value of lowering the residual evaluation cost.*

For instance, suppose the shared-path mathematical formulation enabled a supplied-grammar direct evaluator running at 40–50 ms with real output, CRC and delivery.

That would reveal a substantially more promising computational landscape than the present faithful oracle. It would leave considerably more room to acquire the necessary mathematical structure.

Those figures are hypothetical research targets, not existing measurements.

This is why I am particularly interested in the supplied-grammar direct-evaluation experiment that you have just commissioned through Antigravity.

It could reveal whether the new mathematics is capable of establishing a better floor than the existing Open-derived representation.

## 9. My conclusions

| Floor or baseline | Significance |
|---|---|
| **5.16 ms** | Plumbing is not the fundamental problem. |
| **22.3 ms** | Isolated output-write estimate at measured non-temporal bandwidth. |
| **40.55 ms** | Historical diagnostic residual with spelling retained and other parts idealised. |
| **62.19 ms** | Lowest useful composed-oracle median found in the December crossing campaign. |
| **78.39 ms** | Strongest established crossing with real MTF/RLE2, but scanning and inverse construction still supplied. |
| **98.74 ms** | Matched partially idealised pool with real scanning. |
| **151.92 ms** | Fully paid research baseline. |

I have checked the committed experiment registrations, findings and research records on master. I have not rerun the physical experiments, independently verified the raw archives or inspected the unpublished working state of the Persistent agents. I found no newer published fully paid crossing in the material inspected.

The research implication is that the 10 GB/s target is not obviously prohibited by the physical machine. The experiments have already demonstrated considerably faster partial computations.

But the existing route back from those floors encounters very substantial acquisition and representation costs.

**I would now actively investigate whether the new mathematical objects can give us a lower floor in the first place, rather than merely attempting to reproduce the old floor with real construction.**

That could be the most valuable result of the new output-and-spelling swarm.
