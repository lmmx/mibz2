# mibz2 — Proposed development roadmap

The next phase should focus on translating the accumulated research into production releases, improving performance across architectures and interfaces, and then pursuing the next major throughput milestone.

## Release trajectory

| | | |
|---|---|---|
| 0.5.28 | **Single-thread performance and memory efficiency** | Publication underway |
| 0.5.29 | **Compact symbols, parallel Python handover and native ARM acceleration** | Existing production candidates |
| 0.5.30 | **Two- and three-thread performance** | Recover preserved research |
| 0.5.31+ | **Direct output placement and Python–Rust performance parity** | Architectural optimisation |
| 0.6.0 | **Next-generation decoding architecture** | Pursue the 10 GB/s frontier |

## 0.5.28 — Consolidation

Complete publication and populate History with the release's new benchmark records.

- Approximately 35% higher single-thread Wikidata throughput.
- 41% lower single-thread peak Rust memory.
- 36–45% lower Python decompression peak memory.
- Establish independently measured streaming, whole-output and in-memory reader baselines.
- Disclose both waived preflight results.

No further changes should enter this release.

## 0.5.29 — Productionising the research backlog

| Workstream | Candidate | Objective |
|---|---|---|
| Compact symbol handover | [#3399](https://github.com/lmmx/mibz2/pull/3399) | Reduce intermediate memory traffic |
| Python parallel fill | [#3405](https://github.com/lmmx/mibz2/pull/3405) | Accelerate delivery of Python output |
| ARM NEON and PMULL | [#3397](https://github.com/lmmx/mibz2/pull/3397) | Introduce native SIMD acceleration on ARM |

Integrate the already reviewed candidates first. Complete the independent ARM safety review and reconcile its kernels with the compact symbol representation.

Measure the **combined release**, rather than assuming independently measured improvements are additive.

ARM should not unnecessarily hold up the other two candidates if its integration requires substantial additional work.

## 0.5.30 — Optimise the entire thread-count curve

The decoder should perform exceptionally well on modest machines, not merely at peak workstation concurrency.

- Repair the statistical validity rule for [#3402](https://github.com/lmmx/mibz2/pull/3402) before collecting new benchmark data.
- Validate lazy OpenCells routing at two and three threads.
- Investigate four- to eight-thread scaling for additional opportunities.
- Characterise CPU efficiency, memory consumption and routing decisions across processor architectures.
- Preserve the successful single-thread improvements from 0.5.28.

The objective is to eliminate avoidable performance discontinuities between thread counts.

## 0.5.31 onwards — Remove architectural overhead

### Direct output placement

Recover the preserved direct-placement pool research and determine whether decoded blocks can be written into their final destinations without additional materialisation or copying.

Investigate:

- Output offset discovery and scheduling.
- Allocation and first-touch memory costs.
- Intermediate buffers and copying.
- CRC validation and malformed-input semantics.
- Compatibility with compact symbol handover.

The candidate must demonstrate an end-to-end improvement on the workstation before production adoption.

### Python performance parity

Bring Python closer to the underlying Rust decoder's capabilities.

- Expose the in-memory parallel reader through an appropriate Python interface.
- Investigate direct delivery into Python-owned memory.
- Avoid unnecessary copies between Rust and Python.
- Preserve compatibility with the existing API and ABI3 wheels.
- Measure API-return and peak memory independently.

## 0.6.0 — The 10 GB/s frontier

Revisit the decoder's fundamental throughput ceiling using the latest production architecture, rather than historical measurements of superseded implementations.

**Proposed throughput targets**

Wikidata, i9-10900K, matched contracts

| | Released | Research target |
|---|---|---|
| **In-memory public reader** | 6.30 GB/s | 7.50 GB/s |
| **Whole-output Rust API** | 4.05 GB/s | 6.00 GB/s |
| **Long-term in-memory frontier** | 6.30 GB/s | 10.00 GB/s |

Targets are proposed research objectives, not demonstrated or guaranteed performance.

Rebuild the ideal-parts performance model to quantify the remaining costs of:

- Huffman decoding and symbol transfer.
- MTF and run expansion.
- Inverse BWT.
- CRC calculation.
- Scheduling and synchronisation.
- Memory allocation, bandwidth and output delivery.

Prioritise investigations according to their remaining contribution to wall time, retiring architectural bottlenecks rather than repeatedly optimising inexpensive stages.

## Operating principles

- **Release frequently.** Deliver validated improvements without waiting for unrelated research.
- **Recover before reinventing.** Exploit preserved implementations and previous experimental results.
- **Measure before merging.** Retain preregistered adoption criteria and independent reviews.
- **Measure the public API.** Distinguish kernel throughput, streaming throughput, API-return time and verification overhead.
- **Preserve correctness.** Maintain byte equivalence, error semantics, cross-platform support and memory safety.
- **Keep History authoritative.** Every release should contribute reproducible measurements across the supported decoding interfaces.

The overarching objective is to make mibz2 not merely a fast bzip2 decoder on a particular workstation, but an exceptionally performant, memory-efficient decompression library across Rust, Python, x86-64 and ARM.

The proposed version allocations and future throughput targets are recommendations, rather than existing commitments or established performance results.
