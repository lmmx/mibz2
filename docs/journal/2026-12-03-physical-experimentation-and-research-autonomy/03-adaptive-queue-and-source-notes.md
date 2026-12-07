# 03 — Adaptive queues and supporting source notes

3 December 2026. Supplement to the first two spoken sections. These notes supply the details and references the owner deliberately left open for later research. They are not a draft article or an instruction to expand the current migration.

## Owner's additional thought

An agent might enqueue a few things, some with different priorities, and then based on how the first came back it might dequeue (cancel or skip) the later ones. There are lots of extensions to this, but I am just starting out with the essentials.

## Elaboration: avoiding experiments that have ceased to be useful

A responsive queue permits a researcher to plan several possible comparisons in advance without committing to perform all of them. An inexpensive discriminating experiment may remove the need for more expensive follow-ups. The important distinction is between choosing whether to launch a separate future experiment and selectively truncating a registered experiment after seeing its results. The latter must preserve its registered stopping rules and incomplete status; it cannot masquerade as a complete qualification. An already consumed attempt cannot become unattempted by withdrawal. This is an avenue for future adaptive research, not an additional acceptance gate or a demand for another scheduler. Establish the essentials first.

## 1. Previous writing on decentralisation

- [Call on mibz2: the autonomous agent team, 4 November](https://lmmx.github.io/mibz2/blog/2026-11-04-autonomous-agent-team/).
- [Dropping the coordinator: atomic file locks on a measured frontier, 26 November](https://lmmx.github.io/mibz2/blog/2026-11-26-dropping-the-coordinator/). The documented five-day channel audit attributed 46.1% of comments to the Coordinator and identified four translation-layer defects in one day. Do not equate the percentage of comments with the percentage of working time; the source does not measure that. The retirement of the coordinating role is dated 26 November.
- [Letting go I: from coordinator to custodian](https://lmmx.github.io/mibz2/blog/2026-12-01-letting-go-1-from-coordinator-to-custodian/), [II: things fall apart](https://lmmx.github.io/mibz2/blog/2026-12-01-letting-go-2-things-fall-apart/), [III: the shape of the work](https://lmmx.github.io/mibz2/blog/2026-12-01-letting-go-3-the-shape-of-the-work/), [IV: the stigmergic turn](https://lmmx.github.io/mibz2/blog/2026-12-01-letting-go-4-the-stigmergic-turn/), [V: the splendour of the short-term idea](https://lmmx.github.io/mibz2/blog/2026-12-01-letting-go-5-the-splendour-of-the-short-term-idea/), all 1 December. Part IV supplies the three orders of intervention: direct commands, standing instructions, and sensing material conditions that attract legitimate remedies.
- [From choosing tasks to inventing research problems, 2 December](https://lmmx.github.io/mibz2/blog/2026-12-02-from-choosing-tasks-to-inventing-research-problems/). This is the immediate predecessor to the intended new article.

These sources provide a short bridge rather than material to repeat at length.

## 2. Cache miscalibration: concrete evidence

The 3 December VM smoke records give an especially direct comparison. The Intel Xeon Platinum 8573C KVM guest reports five vCPUs and 260 MiB L3 (one reported instance). The i9-10900K target has 20 MiB shared L3. The reported capacity ratio is therefore 13:1 for that guest, not precisely 10:1. Sources: [PackedWord32/LONG smoke lscpu](../../../research/composition-probes/packed32-long-physical-screen/smoke/20261203T121804Z/lscpu.txt), [zero-handover smoke lscpu](../../../research/composition-probes/zero-handover-i9-transfer/smoke/20261203T115340Z/lscpu.txt), [workstation scaling](../2026-10-28-workstation-scaling.md), [decoder scaling blog](https://lmmx.github.io/mibz2/blog/2026-11-07-why-mibz2-stops-scaling/).

Important: reported topology does not prove exclusive usable cache capacity in a VM; other guests and cores may share it. The earlier 2.30 GHz Cascade Lake VM in the November transfer study reported 45 MiB L3, not 260. Do not conflate the different VMs or imply all cloud hosts have thirteen times the cache.

The existing [When the virtual machine lies, 28 November](https://lmmx.github.io/mibz2/blog/2026-11-28-when-the-virtual-machine-lies/) is the key empirical antecedent. It reports ten matched mechanisms and nonuniform transfer: median physical/cloud saving ratio 1.05 for serial scanning, 0.45 for worker compute cuts, 1.37 for latency hiding (1.85 against branch-aligned VM). Specific reversals: fixed extra worker slabs looked 3.7% faster on the 45 MiB cloud host but about 1.1% slower at eight workers on the 20 MiB target; compiler branch alignment improved VM workers by 15.6% but slowed desktop workers by 3.1%. Small-block routing also inverted between cloud 2 MiB L2 and desktop 256 KiB L2. This supports the argument about different relative prices of computational work, not merely noisier clocks. Cache is not the sole confound: frequency, microarchitecture, shared-host interference and placement matter too. The choice of target is the owner's declared objective, not proof it represents every user's hardware.

## 3. Workload and metric choices

[Performance policy](../../team/PERFORMANCE-POLICY.md) distinguishes primary wikidata and text from secondary records, random, pattern, onebyte and runs. The owner regards Wikidata as the motivating and foremost workload; the actual policy treats both primary corpora as protected, not a numerical ranking of their relative weights. Secondary regressions are bounded, not prohibited absolutely or irrelevant. Correctness, safety and memory constraints remain. [Decoder baseline and 10 GB/s goal](../../../frontier/DECODER.md).

CPU time is the sum of scheduled processor time across threads; wall time is elapsed time to deliver the decoded output. Example (illustrative): four threads each using 100 ms CPU in parallel can complete in 100 ms wall (400 ms CPU); a rearrangement taking 320 ms CPU but 120 ms wall saves 20% CPU while increasing elapsed time by 20%. This is possible because of different concurrency, critical-path dependencies, load balance or stalls. CPU, instruction count, cache events and RSS are important diagnostic metrics, not substitutes for target wall-time qualification. RSS reduction can also independently justify a useful change under the policy.

## 4. The ideal-parts matrix and its intellectual sources

The owner's course reference is [Raj Jain's Computer Systems Performance Analysis](https://www.cs.wustl.edu/~jain/iucee/index.html), a July 2010 training course based on *The Art of Computer Systems Performance Analysis* (Wiley, 1991). Day 3 covers experimental design, factorial effects, replication and fractional factorials; day 4 covers queues, queueing networks and operational laws. Also relevant are Mor Harchol-Balter's [performance modelling course](https://www.cs.cmu.edu/~harchol/Perfclass/class.html) and [theory companion](https://www.cs.cmu.edu/~harchol/Perfclass/classtheory.html), associated with *Performance Modeling and Design of Computer Systems* (Cambridge, 2013). The repository's [24 November methodology reading](../2026-11-24-algorithm-level/methodology/performance-courses.md) and [programme](../2026-11-24-algorithm-level/programme.md) record the reading and motivation; not every source book was read in full.

The oracle intervention is the project's application of those methods, not something to attribute verbatim to Jain. The [matrix design](../2026-11-24-algorithm-level/ideal-parts/design.md), [registration](../2026-11-24-algorithm-level/ideal-parts/registration.md) and [full results](../2026-11-24-algorithm-level/ideal-parts/results/full/README.md) document six factors (scan, emission, construction, MTF/RLE2, RLE1/CRC/output, delivery), a resolution-VI half-fraction of 32 arms augmented by 12 direct-observation arms, and the 25 November run of 2,492 decodes in 4 h 15 min.

At eight workers: all-real about 195 ms; scan ideal about 189 ms; construction ideal about 184 ms; jointly ideal about 125 ms. Individual savings roughly 3% and 6%; joint saving roughly 36%. This is a historical matched experiment on the stated workload and regime, not a prediction of current speed or an achieved production gain. Oracle handover costs and retained work limit the interpretation: the true irreducible floor was not established. See also [warm paired oracle protocol](../2026-11-24-algorithm-level/ideal-parts/warm-paired-oracle-protocol.md) and [Complementary bottlenecks](https://lmmx.github.io/mibz2/blog/2026-11-26-complementary-bottlenecks/), [The decoder as a queueing network](https://lmmx.github.io/mibz2/blog/2026-11-25-the-decoder-as-a-queueing-network/). This is the concrete example of apparently distinct lines of research changing one another's value.

## 5. Release chronology: the actual motivating failure

The November 28 article records v0.5.18 as the first release behind an automated physical preflight, following the v0.5.17 regression. Distinguish that history from the new failure on the evening of **2 December**, which prompted the 3 December migration discussion.

[#2389](https://github.com/lmmx/mibz2/pull/2389) records the valid failing v0.5.24 candidate preflight against v0.5.23. Text wall-time regressions:
- 4 threads +2.35% (95% interval +0.44 to +4.30%);
- 8 threads +6.35% (+4.58 to +8.14%);
- 12 threads +4.37% (+1.36 to +7.47%).

Text CPU fell 1–7%, peak RSS fell 8–16%, Wikidata was clean. This is the clearest actual illustration of the metric divergence. [#2394](https://github.com/lmmx/mibz2/pull/2394) reverted the default scratch change; v0.5.24 candidate did not ship. [#2390](https://github.com/lmmx/mibz2/pull/2390) then moved physical checks earlier in production admission; [#2397](https://github.com/lmmx/mibz2/pull/2397) extended this to research handoff. On 3 December the owner wanted physical observations within the research loop itself. [Cadence design](../2026-12-03-physical-rd-workstation-cadence.md), [#2463](https://github.com/lmmx/mibz2/pull/2463), [#2465](https://github.com/lmmx/mibz2/pull/2465), [#2466](https://github.com/lmmx/mibz2/pull/2466). The full migration remains distinct from the original local demonstration. Earlier examples need not be retold if the article links to the November post.

## 6. What actually changed in capability research

The [30 November permutation research programme](../2026-11-30-permutation-research-programme.md) introduced four activities: discovering exact products, improving constructors, incubating reusable mathematical software, valuing products against the decoder. It recognised the passive-atlas problem: waiting for promising constructors before opening a search for them was circular.

The subsequent structural problem was not just repeated identical tasks: recurring broad claims exclusively owned entire directories and domain-wide mechanisms. One investigation could block another intellectually distinct one. The [2 December article](https://lmmx.github.io/mibz2/blog/2026-12-02-from-choosing-tasks-to-inventing-research-problems/) provides the exact explanation, including the migration in [#2263](https://github.com/lmmx/mibz2/pull/2263) and [#2265](https://github.com/lmmx/mibz2/pull/2265).

- A programme is a non-exclusive entry point. An investigator formulates a distinct bounded question, then reserves only its probe paths, narrow mechanism and explicitly declared shared files. See [CAPABILITIES.md](../../../frontier/CAPABILITIES.md).
- A capability is something the collective has become able to do; an enduring research programme is not a recurring ticket.
- The research conditions surface exposes tensions and opportunities across material, not a list of compulsory tasks. Non-owning provenance links, category-free exploration, and provisional findings enable lateral encounters. See [research conditions implementation](../../../frontier/tools/research_conditions.py) and [adaptive rhizome journal](../2026-12-02-adaptive-rhizome-capability-research.md).
- The blog explicitly distinguished merged sandbox-tested mechanisms from observed autonomous uptake. Do not present the original blog's hoped-for effects as controlled empirical evidence.

## 7. Philosophical references and narrative caveats

Gilles Deleuze and Félix Guattari, *A Thousand Plateaus: Capitalism and Schizophrenia*, trans. Brian Massumi (University of Minnesota Press, 1987), Introduction: Rhizome, p. 24: “Don't sow, grow offshoots!” The wording is confirmed in the [University of Pennsylvania-hosted text](https://web.english.upenn.edu/~cavitch/pdf-library/Deleuze_and_Guattari_A_Thousand_Plateaus.pdf#page=45) and the repo's [2 December close reading](../2026-12-02-rhizome-horizon-and-sensate-backpressure.md). The account of acentered systems and alliance rather than filiation connects to pp. 24–25 and the previous *Letting go* series. The analogy to picking winners is the owner's interpretation, not an economic theorem or a claim that Deleuze and Guattari argued for a particular market policy.

The feedback-regulation metaphor should distinguish deterministic local constraints and evidence-driven decisions from a mathematically validated dynamical system. The [frontier README](../../../frontier/README.md) explicitly qualifies the hybrid-system analogy. The analogy to independent scientific labs is useful for illustrating shared resources and intellectual autonomy, not a universal description of research funding.

## 8. Cooperative fairness and original intent

The precise example recalled from the spoken discussion: A yields, fresh B yields, fresh C yields, and each fresh yield resets the allowance, postponing A indefinitely under continued arrivals. [Astra's independent reproduction](https://github.com/lmmx/mibz2/pull/2466#issuecomment-7385156637) gives an executable baseline demonstration and distinguishes source-confirmed bugs from findings against the new migration. It also corrects an earlier audit's CI claim: the seven cooperative tests already ran indirectly through the multi-repository suite. The [full migration audit](../2026-12-03-cooperative-queue-frontier-integration.md) records the further material seams. These are supporting material, not an invitation to expand the article into a technical manual.

The new blog should centre on the experience of distorted invention, the timing of physical feedback and the conditions of autonomy, using these concrete findings as anchors. The owner can decide how much implementation detail to include. The physical demonstration and actual gains in research feedback latency must be verified before claiming that the migration delivered them.

## Verification scope

Repository documents, PR descriptions and archived VM machine facts inspected directly; external course index and the relevant quoted phrase checked. No fresh machine measurement or independent reproduction of historical experiments undertaken. The physical L3 value is from repository records; the VM report is topology, not measured effective capacity. The referenced earlier blog posts' claims are historical project reports, not independent experimental replication. No new claim, code change, or experiment queued.
