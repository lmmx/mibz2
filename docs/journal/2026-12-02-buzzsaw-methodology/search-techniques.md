# Appendix: Buzzsaw’s search methodology and connected techniques

This appendix examines the recorded experiments, source code, design notes and development history behind Buzzsaw. It reconstructs reusable methods and their connections, including failed routes and changes in the questions being asked. All performance figures are historical observations; no benchmarks were rerun for this analysis.

## Source identity and interpretation

Repository: [kiranandcode/fastest-fizzbuzz](https://github.com/kiranandcode/fastest-fizzbuzz). All source links below are pinned to [commit 09d577550253](https://github.com/kiranandcode/fastest-fizzbuzz/commit/09d577550253ce6c1466e7fb8845b1ee602fcdd4), unless a different historical commit is explicitly identified.

**Observed** marks a claim directly supported by a source, retained result or code. **Inference** marks interpretation or a proposed transfer. Historical reports that say a component is unverified describe their then-current state. They must not be read as the present final theorem status. Conversely, final verification does not retroactively establish that every experimental binary was proved.

The most useful reading is a network of interventions, not a heroic linear ascent. The final system recombines an externally sourced representation idea, exact arithmetic invariants, cheap performance probes, measured cache and transport behavior, a revised concurrency protocol, and later proof-driven repairs. Several excellent local improvements fail when connected to the rest of the system.

## Findings that materially change the methodological account

1. **Observed: The reusable-template idea was an explicit import, not an unexplained invention by the swarm.** [docs/design-candidates.md:15–48](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/design-candidates.md#L15-L48) and [docs/sparse-prefix-experiment.md:9–12](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/sparse-prefix-experiment.md#L9-L12) attribute it to David Frank's Code Golf answer. Its important transformation is to preserve suffixes and Fizz/Buzz positions and change only a common prefix. The later progress is in making this representation work with cache geometry, ownership and publication, not discovering periodicity from nothing.
2. **Observed: The straightforward ISA improvements mostly lost.** AVX-512 widening shrank the hot loop from 80 instructions/433 bytes to 49/284 and still lost overall ([docs/avx512-experiment.md:3–7,23–40,74–81](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/avx512-experiment.md#L3-L81)). Masked stores cut one proxy dramatically and could still slow down. These failures directly reject instruction-count or architectural-store-count minimization as sufficient objectives.
3. **Observed: The strongest local sparse service did not compose.** The L1 integration fell to a repeated median 11.212587 GB/s although its isolated service was roughly 94/87 GB/s. Source geometry, fallbacks, calls and profiles explained why the next question had to be about the composed protocol, not another scalar-store tweak ([HANDOVER.md:54–57,82–96](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/HANDOVER.md#L54-L96)).
4. **Observed: The project itself had to simplify its exploratory procedure.** [Commit 429a370](https://github.com/kiranandcode/fastest-fizzbuzz/commit/429a370d92abb58c30a6db6540f8db77a65300df), 2026-11-17 06:08:48 UTC, removed exploratory preregistration, mutation audits, manifests and resealing. Raw numbers plus a one-line experiment log became sufficient; expensive full comparison was deferred until a plausible winner ([docs/status-history-20261117.md:236–240](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/status-history-20261117.md#L236-L240)).
5. **Observed: The final successful family deliberately retained tunable variables within the theorem.** The `NP_*` ranges allow runtime tuning without modifying the proved ELF ([docs/np-design.md:37–53](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/np-design.md#L37-L53); [experiments/np-asm/FROZEN.md:7–10](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/np-asm/FROZEN.md#L7-L10)). This is a substantial reuse strategy: freeze the semantics and code, preserve controlled performance freedom.
6. **Observed: The term “super-optimise” is present, but a formal superoptimizer is not evidenced.** A case-insensitive repository search of Markdown, Python and shell for `super.?optim|stoke|massalin|denali` found only [README.md:3](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/README.md#L3). The observed process is agent-directed architecture/program generation, bounded handwritten variations, measurement and eventual proof. The record does not establish exhaustive or solver-driven code synthesis.

## Technique ledger

### T1. Make the supposed limit itself an experimental object

- **Problem / Observed:** An initial constant-buffer “ceiling” was below the actual formatter in one configuration. The original separate-core splice reference was 33.163 GB/s while Alex reached 40.319 ([docs/transport-ceiling.md:3–7](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/transport-ceiling.md#L3-L7)).
- **Hypothesis / Observed:** The transport control itself had a restrictive layout; the actual objective was not bounded by that one control.
- **Cheapest discriminating test / Observed:** Keep computation absent, then vary page backing, rotating-region count, submission size and pipe capacity in bounded comparisons. Critically, a submission-only control changes 1 MiB requests to 256 KiB while keeping the 1 MiB active buffer.
- **Result / Observed:** Huge backing improved transport substantially; submission-only changed sibling splice 138.336 to 184.278 and separate-core splice 69.271 to 106.297 GB/s. Shrinking both buffer and submissions produced overlapping ranges. Eight-region rotation looked better in a short screen but did not retain its ranking in repeated results ([docs/transport-ceiling.md:205–231](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/transport-ceiling.md#L205-L231)).
- **Connection / Inference:** An “ideal component” is an intervention in a context, not a timeless upper bound. Its own layout and interface may contain avoidable work.
- **Limits / Observed:** The report calls these configuration-specific empirical references, not an upper-bound theorem; splice-to-null is not repeated generation/copying of the logical byte rate ([docs/transport-ceiling.md:21–25,233–250](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/transport-ceiling.md#L21-L250)).
- **Transfer / Inference:** Existing ideal-part studies should retain the contract, footprint, interface and host assumptions of the ideal substitute. Revisit a “ceiling” when a real component exceeds it, rather than treating the excess as impossible or measurement error by default.

### T2. Change what must be recomputed by identifying an equivalence class

- **Problem / Observed:** Rendering every output byte is unnecessary because most textual structure repeats.
- **Hypothesis / Observed:** Within blocks of `10^k` lines, numeric fields share the same high prefix. Reusing a template after `3*10^k` lines preserves low digits and Fizz/Buzz placement because that period is divisible by 15.
- **Cheapest test / Observed:** Independent sparse-prefix assembly with exact decimal state and a full-render fallback, rather than a complete final runtime/proof. The source generates the eight numeric offsets in each 15-line period ([docs/sparse-prefix-experiment.md:31–58](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/sparse-prefix-experiment.md#L31-L58)).
- **Result / Observed:** The first implementation still lost; group6 reached 38.885 versus contemporary Alex 39.655 GB/s ([docs/design-candidates.md:58–62](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/design-candidates.md#L58-L62)). Its representation survived later experiments.
- **Connection / Inference:** A failed implementation does not falsify its reusable invariant. Keep representation, algorithm, geometry and publication as separate experimental dimensions.
- **Limits / Observed:** Early versions used twelve-digit domains; transitions and partial tails had explicit slow paths. Extending to nineteen digits needed a new overflow and wider-prefix argument, not a renamed domain ([docs/sparse-prefix-experiment.md:4–7,55–58](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/sparse-prefix-experiment.md#L4-L58)).
- **Transfer / Inference:** The highest-value research question is often “which results are equivalent under the operation that advances the stream?” rather than “how do we accelerate the existing constructor?” Any bzip2 transfer needs its own genuine invariant; FizzBuzz periodicity is unusually favorable and must not be presumed for arbitrary data.

### T3. Choose arithmetic periods that solve multiple constraints at once

- **Problem / Observed:** A reusable template must preserve both content pattern and thread ownership.
- **Hypothesis / Observed:** Let static work assignment repeat every `G` batches and content residue every 3. Choose ring size `R` a multiple of `3G` and large enough for actual pipe capacity.
- **Cheapest test / Observed:** The C `np` prototype exposes geometry and scheduling knobs; no assembly/proof needed to reject a poor combination.
- **Result / Observed:** The final design's slot `j mod R` always has the same `p mod 3` and the same writer. Ring sizing uses actual `F_GETPIPE_SZ`, not requested capacity ([docs/np-design.md:57–79](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/np-design.md#L57-L79); [experiments/nproducer/np2.c:6–26](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/nproducer/np2.c#L6-L26)).
- **Connection / Inference:** This is more than batching. An arithmetic choice simultaneously removes synchronization ambiguity, preserves reusable content and structures the proof. It turns several interacting constraints into one invariant.
- **Limits / Observed:** Source and theorem have explicit direct-reader/frozen-pipe premises. Actual positive admissions, rather than requested sizes, justify retirement.
- **Transfer / Inference:** Search for layout/partition variables that align multiple invariants: ownership, order, locality, construction scope and recovery. Their value may exceed any individual loop optimization.

### T4. Separate logical work, architectural stores and physical data movement

- **Problem / Observed:** Sparse updates promised much less writing but initially improved service by only about 1%.
- **Hypothesis / Observed:** Perhaps the candidate had accidentally retained full fills or was transport-bound.
- **Cheapest test / Observed:** Count actual paths and addresses in the no-pipe service, then inspect relevant cache events in a separately identified hardware run.
- **Result / Observed:** The baseline and ADDB candidate already wrote the same sparse addresses: 947,200,000 store bytes per 10,800,000,000 logical bytes (~0.08770). There were no full fills inside the timer and no pipe. Both touched essentially every output cache line. This was sparse versus sparse, not full rewrite versus sparse ([experiments/kernel-architecture/PROGRESS.md:70–81](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md#L70-L81)).
- **Further result / Observed:** A compact L2 ring wrote ~0.1284 bytes/logical byte and did no output reads, but achieved only ~59.23/59.28 GB/s. L1 replacement and RFO-normalized quantities remained ~1 cache-line equivalent per output byte ([PROGRESS.md:16–29](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md#L16-L29)).
- **Connection / Inference:** The unit that was reduced was not the unit limiting throughput. This falsifies a mechanism, not the broader representation.
- **Limits / Observed:** Event-normalized “64B-equivalents” are not measured bus bytes; distinct runs are not interchangeable.
- **Transfer / Inference:** Existing ideal-part work can become stronger by naming the unit saved: decoded symbols, constructed records, architectural bytes, cache lines, branch dependencies, syscalls, or admission events. A promise of “less work” is otherwise too underspecified to test.

### T5. Let a counter pattern choose a narrowly scoped revision

- **Problem / Observed:** One small-frame prefix-stream implementation ran ~15.2 GB/s despite a working set designed to fit L1.
- **Hypothesis / Observed:** Byte writes immediately followed by overlapping eight-byte loads blocked store forwarding.
- **Cheapest test / Observed:** Keep the counter in a packed general-purpose register; preserve the exact initialized high-prefix guard and frame layout.
- **Result / Observed:** Service rose to ~75.9 GB/s/core and store-forward blocks fell from 176.86 million to 1.394 million; all 2,464 focused guard/carry/high-region/endpoint cases passed. Still below its 90 GB/s gate, so no runtime followed ([experiments/kernel-architecture/k1-prefix-stream/DESIGN.md:42–50](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/k1-prefix-stream/DESIGN.md#L42-L50); [PROGRESS.md:170–175](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md#L170-L175)).
- **Second instance / Observed:** k2 wide fields had low replacement but ~10.9% cache-line-split stores, arguing against another cache-skew experiment. Guarded four-byte stores improved ~76.99/74.05 to ~89.19/89.59 GB/s ([k2-narrow-fields/DESIGN.md:3–23](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/k2-narrow-fields/DESIGN.md#L3-L23); [PROGRESS.md:170–173](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md#L170-L173)).
- **Connection / Inference:** The counter supports the design of an intervention; the intervention then tests the proposed cause. Profiling does not by itself prove causality.
- **Limits / Observed:** These are component service rates with their guards/fallbacks, not integrated throughput. Some counters cover setup as well as the hot loop.
- **Transfer / Inference:** Agents should be free to redesign a representation when a specific counterexample rejects its presumed bottleneck, instead of spending a fixed sequence on the original diagnosis.

### T6. Reject seductive proxy optimizations

- **Problem / Observed:** Wider vectors, fewer instructions and fewer stores are attractive proxies for speed.
- **Cheapest tests / Observed:** Change exactly interpreter width; test a bounded masked-store design; compare next-period preloads and cache-demotion service without extending the verified ISA first.
- **Results / Observed:** AVX-512 80→49 instructions lost overall ([docs/avx512-experiment.md:3–7,80–81](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/avx512-experiment.md#L3-L81)). Masked line updates reduced retired stores by 59.4% but increased cycles by 9.6%; L1 replacements were essentially unchanged ([PROGRESS.md:153–157](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md#L153-L157)). Guaranteed next-period loads removed >99% RFO requests without improving replacements or service time ([PROGRESS.md:177–180](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md#L177-L180)). CLDEMOTE service slowed ~60.5 to ~8.8 GB/s ([PROGRESS.md:104–107](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md#L104-L107)).
- **Connection / Inference:** The program is constrained by interactions among instruction issue, line transfers, dependencies, visibility and publication. A single low-level count can improve while the actual objective worsens.
- **Limits / Observed:** These results reject the tested forms/geometries, not the ISA extension in every possible implementation. The reports explicitly refuse exhaustive-search or plateau claims.
- **Transfer / Inference:** Keep promising proxy reductions as facts, but require a discriminating time result and a plausible path through composition before treating them as capabilities.

### T7. Use the cheapest implementation layer that can falsify the hypothesis

- **Problem / Observed:** A new renderer, runtime, kernel API and proof extension are expensive to build together.
- **Tests and outcomes / Observed:**
  - Exact 21.6 KB/32 KiB immutable transport: one publisher 54.547 GB/s; alternating publishers 9.978. Reject that geometry before renderer integration ([PROGRESS.md:162–164](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md#L162-L164)).
  - Empty-pipe gate with 81 KB/1 MiB: immutable ungated 134.340 fell to 9.131 with readiness checks and copied fallback; 82.59% copied. Reject before mutable integration ([PROGRESS.md:158–161](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md#L158-L161)).
  - Socket-coalescing bridge rejected before coding: kernel source showed coalescing requires the same page/netmem, not merely adjacent pages of one huge folio ([PROGRESS.md:165–168](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md#L165-L168)).
  - io_uring availability-only setup probe returned EPERM in the worker; the request was a tiny matching preflight, not an implementation premised on availability ([ROOT-REQUEST.md:125–142](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/ROOT-REQUEST.md#L125-L142)).
- **Connection / Inference:** Several different “cheapest tests” exist: source inspection, algebraic contradiction, availability probe, private-buffer kernel, immutable endpoint, full integrated prototype. Select the lowest one that can actually refute the claim.
- **Limits / Inference:** An immutable transport test cannot validate page-reuse safety or establish actual renderer throughput. A component rejection can be decisive only relative to the proposed composition and required headroom.
- **Transfer / Inference:** This is an immediately portable capability: agents own a question and select the minimal convincing artifact, rather than being obliged to construct the initially named implementation.

### T8. Test composition early enough to expose the disappearing assumption

- **Problem / Observed:** Individually fast sparse service and transport did not deliver a fast composed program.
- **Result / Observed:** The integrated L1 candidate's three twelve-second splice runs had median 11.212587 GB/s, range 10.514639–11.836111. Isolated service had been roughly 94/87 GB/s ([HANDOVER.md:54–57,82–96](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/HANDOVER.md#L54-L96)).
- **What changed / Observed:** Integrated alternating hot images used 71,968/90,032 bytes per core at width 11, rather than isolated 35,984/45,016, exceeding the 48 KiB L1. A finite run had 1,111,112 jobs, 1,111,111 FIONREAD calls, 1,603,180 output calls and 22.130% copied bytes. Only 0.01864% of tiles full-filled, so full rewriting was not the dominant explanation. Observed 6.477 μs/frame would need roughly 0.757 for 100 GB/s at that byte mix ([HANDOVER.md:82–96](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/HANDOVER.md#L82-L96)).
- **Connection / Inference:** “Component A is fast” means fast under A's experimental assumptions. The composition duplicated state and introduced retirement/notification/fallback work that removed those assumptions.
- **Limits / Observed:** The source review labels footprint as an explanation to investigate, not a measured causal conclusion. Profile shares overlap/background and are not additive stage fractions. Do not assign the entire collapse to L1 spill alone.
- **Transfer / Inference:** Every fast component should carry a brief record of what makes it fast and which aspects integration can invalidate. Run a thin real composition before polishing the component or completing expensive proof/packaging. This strengthens ideal-parts analysis instead of replacing it.

### T9. Recompose mechanisms after rejecting a particular embodiment

- **Problem / Observed:** Large-ring initial `np` rendering was RFO-bound; continuous publication plateaued with pv despite more rendering cores.
- **Tests / Observed:** The first Phase S prototype tried S=5/large pipe, symmetric publication, a smaller S=4/L2 ring with one-store stamp and publisher rendering, then burst publication.
- **Result / Observed:** Initial blocking np at k2/4/12: 28/82.6/193.5 GB/s. Symmetric publication: k12 only 51–57. S=4 + small pipe + one-store stamp + publisher's one-third work + multi-iovec: k2 ~66, k4 158.6, k8 178–184. Continuous pv16 remained 63–73 for k≥4; burst mode raised it to ~100–104. Burst 5800 lost the k12 splice cell, so 2000 was used there. Adaptive backoff produced 24–35 and was dropped, explicitly “bug or bad policy” rather than a diagnosed universal failure ([experiments/nproducer/README.md:17–26](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/nproducer/README.md#L17-L26)).
- **Connection / Inference:** Once mechanisms are understood, joint changes can be appropriate. Earlier one-variable tests identified constraints; later composition necessarily changes several mutually dependent choices together.
- **Limits / Observed:** These lines are exploratory screens from different parameter combinations. They are not a controlled attribution of each additive gain. The 158.6 k4 S=4 result is not the same system as the final burst-default k4 row; do not create a monotone speed chart out of them.
- **Transfer / Inference:** Treat a failed route as a repository of conditional capabilities. A new protocol may make a previously losing representation useful, and a locally faster special case may be rejected in favor of a family that works across all required cells.

### T10. Freeze the family contract while preserving tuning freedom

- **Problem / Observed:** Different core counts/readers have conflicting best settings; proving every binary variant separately would be wasteful.
- **Design / Observed:** Exact assembly exposes `NP_S`, `NP_PIPE`, `NP_Q`, `NP_PQ`, `NP_IOV`, `NP_BURST`, `NP_PUB` with explicit ranges and validation. Ring and work-assignment invariants quantify over valid values ([docs/np-design.md:28–53](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/np-design.md#L28-L53)).
- **Result / Observed:** Frozen ELF tuning is explicitly not a new code variant; proof covers all values in range ([FROZEN.md:7–10](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/np-asm/FROZEN.md#L7-L10)). The final freeze retains 5 reps × 4 reader/placement cells × 8 core counts × candidate/control = 320 runs, not 320 per cell. k12 splice30 candidate 181.3 versus contemporary 156.8. One reported nonbinding k12 splice16 range overlaps David despite a higher median ([FROZEN.md:12–21](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/np-asm/FROZEN.md#L12-L21)).
- **Connection / Inference:** This amortizes correctness work over a useful performance family. The closed object is semantics/code identity; the open object is tuning under those semantics.
- **Limits / Observed:** Correctness across the parameter range is not a theorem that every tuning is fast. Defaults depend on k, not secretly on reader type ([experiments/nproducer/np2.c:21–27](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/nproducer/np2.c#L21-L27)).
- **Transfer / Inference:** Where possible, prove or validate one general operation with explicit admissible parameters, then let autonomous experiments find situated choices. Do not hard-code every newly found setting into a separate implementation if the same family can express it.

### T11. Measure the measurement, and allow the motivating gap to disappear

- **Problem / Observed:** Historical ordered/David comparisons appeared to show a large gap.
- **Test / Observed:** Freeze original ELF controls; add scoped stage instrumentation with hot numerical functions byte-identical; rerun contemporary originals and derivatives ([docs/stage-profile.md:87–140](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/stage-profile.md#L87-L140)).
- **Result / Observed:** The large gap did not reproduce: ordered 75.492 versus David 78.070, only 3.41%. Instrumentation changed David by −2.35%, comparable with much of that gap, ordered −0.29%. Width 11 sampled elapsed medians were 11.335/11.436 μs. The report declined to reconstruct the historical gap by subtraction ([stage-profile.md:1–19](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/stage-profile.md#L1-L19)).
- **Subtleties / Observed:** Overlapping compute spans must not be added; quantiles of partition rows do not sum; a publisher selected by last arrival is not an intervention on CPU causality; concentrated ~1/64 sampling overhead can distort selected cycles even if gross slowdown is small. One aggregate sampled estimate was 10.49% below its gross rate ([stage-profile.md:44–70,144–190](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/stage-profile.md#L44-L190)).
- **Connection / Inference:** Research productivity includes invalidating a question. A profile that proves its own causal limits can prevent many optimizations against an imaginary historical bottleneck.
- **Transfer / Inference:** Existing profiling should require a small perturbation check and current matched baseline when the claimed gap is near the overhead. Preserve the distinction between critical-path time, inclusive wall intervals, CPU cycles, and normalized counters.

### T12. Keep proof effort close to stable semantics, away from rejected ISA

- **Problem / Observed:** New masked/VBMI instructions would require semantic and byte-decoder work even when slow.
- **Decision / Observed:** Direct VBMI was explicitly rejected because it had no speed benefit to justify added semantics/encoding ([docs/vbmi-template.md:3–12](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/vbmi-template.md#L3-L12)). The later exploratory policy says rejected instructions get no semantics/proof lane ([docs/status-history-20261117.md:236–240](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/status-history-20261117.md#L236-L240)).
- **Parallel reuse / Observed:** Generic decimal-template and carry reasoning began while the speed architecture was still open; historical PHASES records general decimal/template lemmas, exact carry AST and byte correspondence before final architecture selection ([PHASES.md:1946–1955,2014–2034](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/PHASES.md#L1946-L2034)).
- **Connection / Inference:** This is selective parallelism: advance stable mathematical/semantic assets while withholding architecture-specific validation from bad candidates. “Explore first, prove later” is too coarse a summary.
- **Limits / Inference:** Early proof can still be stranded if it attaches to the wrong generated embodiment. The eventual np design differs from the earlier 336/338-body family. Actual reuse needs to be measured before classifying earlier proof work as wasted or reusable.
- **Transfer / Inference:** Retain the execution machinery and reusable oracles. Distinguish research artifacts that expand future search from implementation-specific obligations whose value depends on selection.

### T13. Use proofs and boundary tests as generators of design changes

- **Problem / Observed:** Total output through `L=10^19−1` exceeds 2^64 bytes. A cumulative-byte retirement comparison can wrap long after any ordinary benchmark completes.
- **Repair / Observed:** Replace `ends + C <= A` with modular difference `A−ends >= C`, justified by a bound on the local outstanding distance. [docs/np-design.md:69–77](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/np-design.md#L69-L77) explicitly calls the previous test wrong past 2^64. [Commit 186ae2f](https://github.com/kiranandcode/fastest-fizzbuzz/commit/186ae2f5de1322323898f4e118576b72d518dfaf) is the wrap-safe release-test revision.
- **Connection / Inference:** Formalization supplied information that ordinary timing would never produce. It also changed the algorithm's safe expression, rather than merely certifying completed code.
- **Limits / Observed:** The old C prototype still contains the older formula in comments/code; final assembly identity and design matter. Don't infer final bug status from an earlier preserved experiment.
- **Transfer / Inference:** Use proof-shaped questions early at the seams that make ambitious recomposition possible: ownership, bounded counters, order, partial work, fallbacks and errors. They can cheaply invalidate a whole architecture before a full proof effort.

### T14. Reduce exploratory ceremony while preserving evidence and completion pressure

- **Earlier validation load / Observed:** PHASES reports a 349-file audit and 696 bad-record mutations around a fixed split, a 503-file/1,152-mutation scaling audit, and a 1,200-file/17-control quiet static audit ([PHASES.md:1956–1961](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/PHASES.md#L1956-L1961)). Those numbers alone are not effort estimates.
- **Intervention / Observed:** [Commit 429a370](https://github.com/kiranandcode/fastest-fizzbuzz/commit/429a370d92abb58c30a6db6540f8db77a65300df) removed exploratory preregistration/manifests/mutation audits/resealing. Raw numbers and one-line logs suffice; comprehensive matched comparison happens for plausible winners. The same sources still require actual bytes, retained errors and a final joint speed/correctness endpoint ([PHASES.md:1962](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/PHASES.md#L1962); [docs/status-history-20261117.md:236–240](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/status-history-20261117.md#L236-L240)).
- **Connection / Inference:** Evidence depth follows the decision being made. A cheap losing experiment needs enough evidence to reject or reopen its hypothesis, not a promotion package. A candidate entering the baseline needs much more.
- **Limits / Inference:** This was not an A/B trial of process styles. We cannot attribute a particular speedup to the policy change from chronology alone; valuable hardware access and objective changes occurred nearby.
- **Transfer / Inference:** Keep autonomous swarms and durable continuation. Remove mandatory packaging between cheap hypothesis and result. Make the short record answer: what changed, compared to what exact control, under what conditions, what happened, and what next fact would reopen it.

## A map of productive connections

| Connection | What moves across it | What it enables / breaks |
|---|---|---|
| Human sparse-template algorithm → exact arithmetic representation | Shared prefix, fixed suffix, residue period | Removes most regeneration while preserving a small semantic model |
| Arithmetic representation → ring geometry | Multiple of3 for residue; multiple ofG for writer ownership | One arithmetic condition serves content reuse and concurrency |
| Sparse architecture → cache counters | Architectural changed bytes contrasted with line movement | Rejects “few bytes written means little physical work” |
| Component microbench → real composition | Working-set size, handoffs, retirement, fallbacks | Exposes assumptions that disappeared when components were combined |
| Transport-only probe → architecture rejection | Same geometry/API with no renderer | Kills a pipeline before implementing/proving its expensive numerical path |
| Cache-local rendering → publication pacing | Burst size, backoff, multi-iovec, publisher compute share | Trades local speed for throughput across required readers/core counts |
| Stable semantics → parameter-family proof | Admissible ranges and ownership invariants | Permits retuning without changing verified code |
| Proof obligations → code repair | Counter bounds and reader lifetime | Finds long-horizon wrap bug inaccessible to normal benchmarks |
| Failed experiment → next diagnostic | Exact failed hypothesis plus context | Avoids both blind repetition and premature universal rejection |
| New phase/decision → evidence depth | Screen, composition, promotion, verification | Removes exploratory bureaucracy while retaining a strong release endpoint |

The important structure is multiple feedback loops. Measurements alter representations; representations alter proof boundaries; proof boundaries alter code; interfaces alter the meaning of microbenchmarks. It would be inaccurate to force these into a single one-way “study → optimize → prove” pipeline.

## What superoptimization means here

Primary references:

- Massalin, [*Superoptimizer—A Look at the Smallest Program* (1987)](https://www-leland.stanford.edu/class/cs343/resources/superoptimizer.pdf).
- Schkufza, Sharma and Aiken, [*Stochastic Superoptimization* (ASPLOS 2013)](https://theory.stanford.edu/~aiken/publications/papers/asplos13.pdf).
- [Official STOKE project](https://stanfordpl.github.io/stoke/).

**Observed, primary-source definition:** Massalin searches instruction sequences in a chosen ISA subset for the shortest equivalent implementation; cheap execution tests eliminate most candidates before expensive equivalence work. It is restricted enough to make the enormous program space tractable. STOKE searches loop-free binary programs stochastically, combining correctness/performance costs, and explicitly gives up completeness. Thus modern “superoptimization” need not imply exhaustive search or proved global optimality. STOKE's infrastructure distinguishes tests, bounded checking and all-input equivalence.

**Observed, Buzzsaw evidence:** Generated assembly offset families, manually selected ISA variants, scalar-state redesigns, C prototypes and parameter knobs are all present. An automated enumerator/SMT-guided search/MCMC code optimizer is not evidenced in the searched source. Later Lean proof of one selected ELF is not itself an optimizer.

**Inference, practical transfer:** Separate three activities:

| Activity | Search object | Useful correctness boundary |
|---|---|---|
| Autotuning | Parameters of an existing algorithm family | Family invariants and legal parameter ranges |
| Program/architecture search | Representation, dataflow, loops, layout, protocol | Explicit semantic contract and contextual composition checks |
| Local superoptimization | Small instruction/program fragments with fixed behavior | Precise preconditions, inputs/live outputs, memory/flags and equivalence checker |

For an actual local superoptimization pilot, choose a small hot transformation with stable semantics; give the search a grammar/ISA subset, objective and budget; filter candidates cheaply; use independent equivalence or counterexamples; remeasure within its real caller. Include flags, aliasing, valid-input constraints and memory footprint, not just output values. The first bottleneck is finding a valuable bounded boundary, not installing a general optimizer and asking it to discover the whole decompressor.

## Time allocation: what can and cannot be recovered

### Direct data

The retained [N-producer run log](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/nproducer/raw/runs.jsonl) gives the following reproducible occupancy totals:

| Quantity | Value | Meaning |
|---|---:|---|
| Recorded run rows | 988 | Includes controls and experiments, including later-excluded evidence |
| First run timestamp, UTC | 2026-11-18 14:14:26.450165 | First recorded start |
| Last run timestamp, UTC | 2026-11-18 17:09:32.579720 | Last recorded start |
| Span between first and last start | Approximately 175.10 minutes | Calendar span of this log, excluding the last run’s duration |
| Sum of requested durations | 2,964 seconds / 49.40 minutes | Every recorded request was three seconds |
| Sum of recorded `wall_seconds` | 2,965.552922 seconds / 49.43 minutes | Cumulative measured pipeline occupancy |
| Harness status | 988 `ok` | Harness completion; separate from admissibility of a performance comparison |

The following script reads the pinned historical log from an existing clone. It performs no build, benchmark or network operation. Run it from the repository directory:

```python
import json
import subprocess
from collections import Counter
from datetime import datetime

commit = "09d577550253ce6c1466e7fb8845b1ee602fcdd4"
path = "experiments/nproducer/raw/runs.jsonl"
raw = subprocess.check_output(
    ["git", "show", f"{commit}:{path}"], text=True
)
rows = [json.loads(line) for line in raw.splitlines() if line.strip()]
starts = [datetime.fromisoformat(row["utc"]) for row in rows]
print(json.dumps({
    "rows": len(rows),
    "first_start_utc": min(starts).isoformat(),
    "last_start_utc": max(starts).isoformat(),
    "start_span_seconds": (max(starts) - min(starts)).total_seconds(),
    "requested_seconds_sum": sum(row["requested_seconds"] for row in rows),
    "wall_seconds_sum": sum(row["wall_seconds"] for row in rows),
    "status_counts": dict(Counter(row["status"] for row in rows)),
}, indent=2))
```

The 988 completed rows are not 988 scientifically admissible comparisons. The [experiment README](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/nproducer/README.md#L26) excludes a 95-run contaminated comparison when another project drove host load to 30 and David’s k12 rate to 0.8 GB/s. Harness completion and admissible performance evidence are separate labels.

Historical commit anchors:

| Marker | Commit | UTC commit timestamp |
|---|---|---|
| Original phase 0 bootstrap | [aee083e](https://github.com/kiranandcode/fastest-fizzbuzz/commit/aee083e954a3a04ebe20f2e2fbcf24fbcbb76707) | 2026-11-16 18:48:36 |
| Procedural-lightness intervention | [429a370d92ab](https://github.com/kiranandcode/fastest-fizzbuzz/commit/429a370d92abb58c30a6db6540f8db77a65300df) | 2026-11-17 06:08:48 |
| N-producer C prototype checkpoint | [24cf3e892b4a](https://github.com/kiranandcode/fastest-fizzbuzz/commit/24cf3e892b4a8426b6af921a8987053ab0e53131) | 2026-11-18 14:44:20 |
| Exact ELF freeze | [a0ab9d14829e](https://github.com/kiranandcode/fastest-fizzbuzz/commit/a0ab9d14829eb55262f8dd6407abcb753fc14b40) | 2026-11-18 17:10:56 |
| Unconditional final theorem | [e6d5fde40667](https://github.com/kiranandcode/fastest-fizzbuzz/commit/e6d5fde40667df53fd1e90d4059c09bfc21a22e1) | 2026-11-20 16:36:31 |

These are repository events, **not task start/end times or agent-hours**. The roughly 49.4 benchmark minutes cannot be subtracted from 175.1 to claim 125.7 minutes of “thinking”; that remainder includes preparation, correctness testing, waits, parallel work and possibly incomplete logging. Commit count, Markdown length and mutation count likewise do not measure research effort or usefulness.

### Proposed comparison with mibz2 — interpretation, not already measured

Use comparable units: episode-level active agent time if available, benchmark-occupied wall time, shared-runner waiting, validation/proof time, integration time, and packaging/review time. Attach the causal role separately: changed a representation, falsified a mechanism, produced a reusable instrument, promoted a speed gain, exposed integration failure, or repeated known evidence. A negative probe with a decisive architectural rejection can have higher value than a tiny positive gain.

Do not start by mandating fixed percentages across phases. Reconstruct a sample first, disclose missingness, then change the next block of work. The likely useful control is how long a question continues without changing a decision, not how many tasks or proofs were completed.

## Implications for mibz2 — inference

- Existing ideal-parts analysis is valuable; the refinement is to attach assumptions and actual composition invalidators, and to measure the cheapest missing interface cost early.
- A capability can be a reusable constructor, a way to avoid construction, a transformation law, a validated search grammar, a counterexample generator, or a composable protocol. It need not be a polished module or a task-tree leaf.
- Organize attention around current unknowns (representation, physical work, interface, correctness, composition, promotion), with permission to move among them as evidence changes. Avoid a rigid serial phase tree.
- Keep local autonomy: a question owner chooses experiments and continues through negative results until a decision-worthy result or a concrete blockage. A short failed probe should immediately redirect the next probe, not trigger a user conversation or an elaborate closeout.
- Cheap screening and high-integrity promotion are compatible. The expensive package belongs to the point at which a result would change a trusted baseline, public claim or release artifact.
- Treat “we tried it” as incomplete unless the record says which hypothesis, geometry, inputs, machine, composition and failure mode were tested. This prevents both repeated dead ends and false permanent bans.
- Make a tiny true-superoptimization pilot conditional on a worthwhile bounded hot kernel. Large gains are still more likely to require representation and protocol changes than searching arbitrary instruction strings around today's full architecture.

