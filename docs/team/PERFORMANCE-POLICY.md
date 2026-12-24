# Performance trade-off policy

*Set by Louis on 10 November 2026, in the Coordinator's session. It is his rule (RULES D), and it applies from this date forward.*

> "Correctness, memory safety, and reproducible evidence remain mandatory. Perfect performance across every workload, complete causal explanations, and exhaustive experimental certainty do not."
>
> "Optimise for useful speedups merged per unit of engineering effort. Every further investigation needs a specific, near-term integration decision. Stop allowing process to become the product."

## 1. Never negotiable

A change merges or becomes a default only with all of these:

- **Correctness:**
  - byte-identical output on every bench corpus;
  - its equivalence and differential tests pass;
  - corrupt input gives the same error as before.
- **Memory safety:** new `unsafe` code meets B5. That means a written safety argument; Miri, differential, fuzz and mutation testing; and an adversarial review by an agent other than the implementer.
- **Reproducible evidence:** the figures come from CI's paired bench, or from a workstation run under C5, archived with its digest.
- **Machine-code parity (owner direction, 20 December 2026):** every paired kernel or binary comparison confirms from the machine code (`objdump -d` / disassembly check archived with the bundle) that both arms were compiled with the same target features and that the hot loop is the intended one, before any result is reported. (The hill-climb session's K1 "-24.5%" was a baseline missing `#[target_feature(enable = "avx2")]`.) Scope (Louis, 20 December 2026): research comparisons (research kernels and hand-built comparison binaries, where one arm can silently lack a target feature), not release gates, which compare published library versions built by the same harness with identical flags; a lost feature there is a real regression the timing catches.
- **Green CI** on the exact head merged.

## 2. Performance: Wikidata wall time objective, breadth guardrails

**The objective is Wikidata wall time.** The other corpora (`text`, `records`, `random`, `pattern`, `onebyte`, `runs`) are **guardrails**: no regression beyond the tolerances below. They are constraints, not equal-weight objectives.

| class | corpora |
|---|---|
| **primary** | `wikidata` (objective), `text` (guardrail with delegated envelope) |
| **secondary** | `records`, `random`, `pattern`, `onebyte`, `runs` (guardrails) |

**Secondary target (owner decision, 24 December 2026):** English Wikipedia articles, for the fallback-heavy route,
on representative pinned windows (`research/composition-probes/enwiki-fallback-route/results/windows.tsv`) and
reported separately. It is not a primary corpus: a gain there does not meet rule 1 below, and no Wikidata guardrail
is relaxed for it ([decisions.md](../journal/decisions.md)).

**Use the cost model asymmetrically (owner direction, 20 December 2026).** Paper pricing (`research/cost-map/plan.py`) may kill a candidate **only on the Wikidata objective**, where the model is calibrated against the i9. On guardrail corpora the model only flags a risk, which the i9 breadth run decides. Never kill a viable idea on an uncalibrated guardrail prediction.

A performance change is **accepted** on its CI paired bench when all of these hold:

1. **A primary gain:** at least one primary corpus is faster in wall time beyond noise (its 95% interval excludes zero) at one or more thread counts.
2. **Primary losses are weighed by workload, Wikidata first** (owner decision, 14 December 2026,
   #3336; prospective). Wikidata is the principal workload and has precedence over the generic
   `text` corpus. A statistically significant loss is not by itself a product-level reason to
   reject a change; small costs on the less important primary workload must not routinely block a
   substantially larger gain on the principal one.
   - **No primary loss beyond noise:** accepted, as before.
   - **Delegated envelope.**
     - **Small guardrail / secondary-corpus loss (owner decision, 20 December 2026; prospective):**
       a non-Wikidata (`text` or secondary-corpus) wall loss of **at most 1.5%** beyond noise (point
       estimate ≤ 1.015) is within the delegated envelope when at least one Wikidata cell gains
       beyond noise in the primary build and no Wikidata cell regresses beyond noise. Larger
       secondary losses still come to the owner.
     - **Larger `text` loss (> 1.5%, up to 5%; owner decision, 14 December 2026):** a `text` wall
       loss beyond noise is accepted by rule, and reported with its thread counts, percentage and
       absolute milliseconds, when all of these hold:
       - there is no Wikidata wall loss beyond noise at any thread count;
       - every `text` cell is at most 5% slower (point estimate) at every thread count;
       - some Wikidata cell is at least 5% faster beyond noise (any thread count; it need not be
         where `text` loses);
       - that cell's conservative gain (1 − its interval's upper end) is at least three times the
         largest `text` loss (its point estimate − 1).
   - **Owner-reserved:** any Wikidata loss beyond noise, and any `text` loss outside the envelope,
     needs Louis's sign-off (the claim's `needs_louis`). The integrating author may defer or abandon
     such a change without asking, and may still refuse a loss inside the envelope whose absolute
     cost is excessive for realistic workloads (the envelope is relative; milliseconds are reported
     and weighed, not bounded), recording the reasoning, as for rule 4.
   - Effect sizes, confidence, CPU (§2d) and memory (rule 4) are reported and weighed as this
     section says; correctness, memory safety and bounded resources (§1) and independent review are
     unchanged. One definition, `bench/primary_tradeoff.py`, is used by the §3.5 release judge, the
     §5c recalibration scorer (`two_arm.py --primary-rule 2026-12-14`), new adoption scorers and the
     trade-off sensor (§2a); a scorer frozen for an earlier registration keeps its frozen verdict,
     and production admission is assessed under this rule.
   - Calibration (the owner's cases): `bench-retained-rank-stack-i9` (`text` 1T +1.3% against
     Wikidata x1 1T −2.1% and x4 10T −3.9% `jcc32`, 20 December 2026), whole-output first-touch
     (Wikidata 0.77–0.78 at 8–20T against `text` +1.4–3.3%) and the pinned-4 lazy 3/12 retune
     (Wikidata 0.67 against `text` 4T +3.2%) are inside; the pool dispatch at 10T (Wikidata 0.94
     against `text` +15.8%) is outside.
3. **Bounded secondary losses:**
   - **At most 1.5% slower beyond noise (owner decision, 20 December 2026):** within the delegated
     envelope when at least one Wikidata cell gains beyond noise in the primary build and no
     Wikidata cell regresses beyond noise (see rule 2). Larger secondary losses outside the
     tolerances below still come to the owner.
   - **Up to 5% slower** (point estimate, wall time) at any thread count: accepted, and listed in the PR.
   - **More than 5%, up to 10%:** accepted only if the PR shows the primary gain at that thread count is at least twice the loss. It must also say why the workload matters less.
   - **Narrow `random` exception (owner decision, 29 November 2026):** a loss above 5% and at most 6% on `random` (point estimate, wall time) is also accepted if, at that same thread count, at least one primary corpus is faster beyond noise and there is no primary loss beyond noise anywhere. Report the actual trade-off; all other secondary limits and the memory, correctness, safety and exact-head CI gates are unchanged.
   - **More than 10%:** needs Louis's sign-off (through the claim's `needs_louis`). The integrating author may defer or abandon such a change without asking.
4. **Memory: peak RSS is a resource cost to weigh, not a veto** (owner direction, 14 December
   2026; prospective). Elapsed time and throughput are the principal performance objectives.
   *Memory safety* stays in §1 and is never negotiable; *memory economy* is negotiable.
   - **Up to 10% growth on every corpus and thread count:** accepted; the bench table reports it.
   - **More than 10% growth** on any corpus or thread count is a trigger for reporting and
     proportionate assessment, not an obstruction. The PR (and its delta) states, for each such
     cell, the growth in percent and in MiB and the run that measured it. Such growth is
     **accepted by rule** when all of these hold:
     - the change has a **substantial** established primary gain: rules 1–2 hold, and at least
       one primary corpus is at least 5% faster in wall time beyond noise at some thread count.
       That gain may be on any primary corpus and thread count; it **need not be in the cell where
       memory grows**. Substantial primary throughput gains can justify modest memory increases on
       other corpora and thread counts;
     - the **allocation** is bounded, not only the measured RSS: every extra allocation,
       reserved or committed, is at most a fixed amount, a fixed amount per worker, or a fixed
       small multiple of a buffer the call must hold anyway (its input or its output). Memory
       that grows faster than that with input size, or without limit with thread count or
       time, is unbounded. An up-front reservation larger than the data needs, and its behaviour
       when the allocation fails, is assessed here even when it never shows in RSS (for example,
       #3294's reservation of a multiple of the expected output and its abort path). The PR
       shows this from the code and from the measured cells;
     - the **absolute** growth is modest for realistic hardware: at most 64 MiB of peak RSS per
       process at every measured cell, not counting output pages the call would hold
       anyway by the time it returns (for example, output touched earlier).
   - **Otherwise** (bounded growth with a primary gain under rules 1–2 that is below 5%, or
     above 64 MiB per process): the integrating author weighs the absolute cost against the
     throughput gain and realistic target and laptop hardware, records the reasoning in its
     delta and PR, and owns the outcome. They accept it when the gain clearly outweighs the
     cost, and refuse or defer growth that is genuinely excessive for that hardware, such as
     an amount an ordinary laptop could not absorb at the default thread count.
   - **Still refused:** unbounded growth (a leak, or memory that scales without limit with input
     size, thread count or time) is a defect to fix, not a trade-off; and any change that is not
     memory-safe under §1.
   - **Prefer shipping:** a modest, bounded memory cost is never by itself a reason to require a
     size or input restriction, another optimisation round or a further experiment before
     adoption. An author may still offer one as a later follow-on.
   - **Scorers and sensors implement this, not only this page:** adoption scorers, the trade-off
     sensor (§2a) and completion checks classify growth that meets the accepted-by-rule clauses as
     acceptable, report other bounded growth for weighing rather than as a hard memory guard, and
     treat only unbounded growth as a block. As in §2b and §2d, a scorer frozen for an
     experimental registration keeps its frozen verdict; production admission is assessed
     separately under this rule.

   (Louis, 18 November 2026: the 10% line is a trigger for weighing, not a ban. The first case was
   WideLazyCells: 16.2% less wall time for 13.9% more peak RSS at 8 threads, and 12.2% for 15.9%
   at 10, +25 MB on Wikidata only. LOG 6975512468. Louis, 14 December 2026, on whole-output
   first-touch's 11–14% peak RSS growth on `text` 4T and `random` against an 18.2% wall-time
   reduction on Wikidata 10T: "throughput takes precedence over modest increases in peak RSS
   ... The distinction between memory safety and memory economy is essential. The former should
   remain uncompromising. The latter should be negotiable.")

**A memory gain is a gain** (Louis, 21 November 2026: "a major memory gain and no perf regression is also well worth shipping! Don't hold it"). A change that cuts memory without speeding the decoder up is **accepted** when all of these hold:

1. **A primary memory gain:** peak RSS on a primary corpus falls by at least 10%, beyond noise (its 95% interval lies wholly below 0.90 of the base), at one or more thread counts where the new code runs. The measurement is a paired run that executes that code: CI's bench, a paired native end-to-end run reported in the PR (head against base, interleaved rounds, with an A/A control), or a workstation run (C5).
2. **No primary loss outside rule 2's delegated envelope:** a primary wall loss beyond noise, in that run or on CI's paired bench, is accepted only inside §2 rule 2's envelope. The envelope still needs its Wikidata wall gain; a memory gain does not stand in for it.
3. **Bounded secondary losses**, as in rule 3 above.

Such a change merges and releases like a speed gain (RELEASING §1). It is never held for want of a speed gain, and it needs no workstation run unless its memory gain appears only on the target machine. Where its code runs only at thread counts CI can't reach, as with the Open kernel at 6–20 threads, the paired native run in the PR is the evidence, and CI's bench shows there is no loss elsewhere. A change with no memory gain and no speed gain is not a gain under either rule.

**Routes are gated on general properties, never on CPU identity** (Louis, 17 December 2026; `docs/journal/decisions.md`). No production decision in `src/` may depend on the CPU's vendor, family, model or name. A route measured on one machine is gated on properties the library observes: instruction sets, physical cores, cache size, affinity, CPU quota, and properties of the input. An exact match of those properties chosen to single out the measured machine (its cores plus its cache, say) is identity in disguise and is not allowed either. `tests/cpu_identity.rs` fails if identity returns.
- **Judging the gain:** a route is judged on the machines that measured it: the i9 (C5), and CI's free runners where their CPUs allow the thread counts. Another machine is not rented or provisioned for it.
- **Where evidence is missing:** where the evidence does not support the route on a class of machines, such as low core counts, the older route is chosen there by a general property such as core count. Where the property admits machines nobody has measured (other CPUs of the same core count, say), the changelog says so and says how a user selects a different plan.
- **Inactive elsewhere:** where the route is not taken, a deterministic check that it is not, plus a neutral CI bench, shows it stays inactive. Statistical non-inferiority is not required where the code path is not taken.

**Adaptive dispatch is fair; changing the measurement is not** (Louis, 19 November 2026: "it is ok to detect properties of the input and switch approach accordingly but not to artificially modify the benchmark etc"; reinforced 20 December 2026).
- **Allowed (and required for mixed block effects):** when a change helps one class of block and hurts another, route per block on an intrinsic property known before the costly work, such as run density or run structure. LazyCells' density line is an example. The rule should predict which route is cheaper, fitted to measured per-block cost, not to which corpus a block came from. It must hold on held-out data that wasn't used to fit it. Never route by recognising a corpus or file.
- **Not allowed:** changing what is measured so that a candidate passes. That covers adding, dropping or reweighting corpora, loosening a guard or bound, swapping the reference, or moving a threshold after its data has been seen.
- The bench corpora, their classes above and the registered guards stay as they are. A dispatch rule passes or fails on them unchanged.

**One bench run decides.** A regression flagged in a secondary corpus is weighed under rule 3, not re-run to settle it. Only a flagged primary regression gets one re-run; if it shows again, it stands.

### 2a. Sensed performance trade-off pressure (owner direction, 1 December 2026)

**Distinguish experimental truth from production value.** A frozen STOP is an immutable answer to
its registered question, not a universal judgement that the mechanism is worthless. A valid result
with a substantial useful gain and a disproportionate performance-only veto should attract a
bounded, independent trade-off assessment or a distinct rescue, rather than silently disappear
from the adoption frontier.

The value order is Wikidata first, text next, and other corpora according to their demonstrated
relevance to real use. The synthetic guards still reveal real costs and mechanisms. Do not silently
demote the primary-loss rule (§2 rule 2, with its delegated envelope), invent workload-frequency weights, or treat the count
of passing cells as a vote. Until a reviewed prospective change specifies more, the numerical
limits and corpus classes in §2 remain binding. The owner has not set a new ordering among the
other corpora or a blanket numerical waiver.

A trade-off assessment reads the complete valid paired result and frozen registration. It states
the absolute and relative costs, uncertainty, machine, affected corpus/thread cells, significance
of the gain (including memory), scope and causal evidence where available, and whether the loss
is isolated or widespread. Compare the useful value and the cost of further rescue work; retain
all guard results. A small low-value regression can be worth accepting; a single critical
correctness, memory-safety, evidence-validity or serious primary failure can still be decisive.

A sensed opportunity has three possible dispositions: a separate production-admission decision
under standing or explicit owner authority; a distinct, credible bounded rescue under the ordinary
claim rules; or a reasoned defer/decline. Prefer the shortest defensible route; do not require
perfection or an exhaustive causal investigation as a precondition for a useful change. Where
authority for a trade-off is already delegated, decide without asking again. Where a loss remains
owner-reserved, expose the precise trade-off and recommendation once (not a repeating approval
loop). Never make sensing itself a waiver of §1, C2, C6, memory limits, holds, or merge gates.

**Initial application, Segmented scratch (#1819 / #1872).** The owner explicitly requests rescue
and accepts consideration of the isolated measured pattern/1 regression as an exception to the
usual secondary veto: +12.25% wall (41.70 to 46.85 ms), against the demonstrated primary RSS
reductions and multithread gains. This is authority to pursue a separate production admission
without treating that historical trade-off as an automatic veto, not to reclassify the old STOP
or merge a stale candidate. Independently verify the exact candidate/current baseline,
preservation of the gains, all other applicable checks and absence of a new or materially worse
regression; use current applicable evidence, with new paired validation only where needed under
the normal C6/production rules. The measured historical loss bounds this specific exception;
it is not a general 12.25% allowance. If a distinct decoupled-flush rescue is cheaper or more
valuable, retain that alternative, but it is not an obligatory prerequisite to accepting a
defensible trade-off. Do not rerun the original registration unchanged or alter its gate table.
See the original readback in #1872 and the owner decision journal.

The mechanical signal is to be implemented through the existing shared frontier and result-to-release
projection. It attracts assessment/rescue, not adoption authority, no new launch or reserved role.

### 2b. Experimental ambition is not an adoption veto (owner direction, 2 December 2026)

**Standing production acceptance is §1 and §2, not a participant's additional experimental
target.** A locally chosen minimum effect, all-cells win, instruction count, CPU-time proxy,
tighter memory/guard band or exploratory continuation criterion may answer a useful bounded
research question. It must not silently acquire the authority to reject a useful production
change that meets the standing policy. Prospectively, register research targets as hypotheses
or information objectives, not additional production conditions; any genuinely necessary
stricter production condition must have an explicit applicable owner-approved basis before
data. Do not invent minimum percentage gains in place of §2's primary wall-time gain beyond
noise, or require an improvement at every count/build when §2 does not.

**Keep both decisions distinct.** Every historical and new frozen PASS/FAIL/STOP, raw
measurement, guard and registration remains as recorded (C2). A failure to establish a
specified minimum magnitude is not evidence of harm, nor a reason to require a different
implementation. If complete, valid evidence shows a credible useful gain but an auxiliary
threshold alone prevents continuation/adoption, preserve the exact candidate and evidence
and proceed by the shortest existing ordinary production-validation/admission route under
§1–2. A statistically supported primary wall-time gain needs no additional minimum-effect
proof. A supported primary CPU-time gain, instruction reduction or other credible component
gain may justify ordinary paired CI/native or, where needed, reviewed target validation;
it does not by itself satisfy the wall-time acceptance rule. Check all relevant primary,
secondary, memory, correctness, safety, evidence and exact-head gates. Missing evidence
is unknown, not a PASS; genuine primary harm or a standing-policy violation retains its
ordinary disposition. Do not require a noisy unchanged rerun, a second implementation,
a new approval or a separate owner exception merely for missing the auxiliary target.
Do not retroactively re-score, waive an actual standing requirement or merge on a local
diagnostic alone. Use existing claim/continuation and review paths; no extra spend.

Apply this distinction also to preserved historical candidates: use the evidence already
available to identify exact still-relevant candidates stranded solely by auxiliary targets;
inspect current source and actual successors, deduplicate and advance the cheapest valid
route or record a concrete reason to defer. No wholesale reopen or unchanged benchmark
retries. Extend the existing performance-tradeoff-pressure projection to detect this
third evidence class (established benefit, unestablished target magnitude, or other
auxiliary-only veto) using exact-pin structured evidence, rather than a new procedure or
approval queue. A signal is not acceptance. The existing §2a assessment, hard gates,
ownership, budget, and independent C6 review where applicable remain binding.

Immediate application: #2313, default-a5a6a-fast-build. The frozen VM clause 3 STOP
remains: the JCC-32B CPU upper confidence bounds 0.9934 and 0.9840 exceed its local
0.960 target, but all four primary CPU intervals lie below unity. Owner authorises
progress of the preserved guarded V2 candidate (6908d990) through ordinary §1–2
production validation, not repetition of the old VM gate or immediate adoption.
Resolve the pending owner-decision field through the existing claim/handoff; verify
current exact candidate/base, V2-specific evidence and all ordinary CI/bench gates.
No new owner decision is required merely because of the 4% auxiliary target.

Owner clarification, 2 December 2026 (issue #944, comment 7360664519): this is standing authority across all harnesses, not a one-off permission workflow. Do not create or retain `needs_louis` for ordinary production validation/admission already authorised by §1–2 merely because a research target failed. Resolve such stale blockers through normal claim/continuation and review paths; escalate only an actual owner-reserved exception. Preserve frozen verdicts, exact-head checks, holds and release candidate protection.


### 2c. Early physical target validation (owner direction, 2 December 2026)

Physical measurement informs the next development decision throughout research and production, before committing to expensive release validation. Prefer the cheapest valid registered comparison; preserve exact build/input pins, balanced units, telemetry, settling and the cumulative budget. Only prospectively divisible experiments may yield at complete measurement boundaries; final qualification still requires its entire registered grid. VM/CI gains are not evidence of many-worker performance on the physical
target. The v0.5.24 candidate 4806dd53 (#2341, failed gate #2389) reduced text CPU and RSS
but regressed physical text wall time at 4, 8 and 12 threads; the preceding 54-minute
recalibration could not rescue that failure.

**Wall time is the decisive performance outcome (owner clarification, 2 December 2026).**
Lead research handoffs, production assessments and release reports with end-to-end elapsed
wall time or throughput derived from elapsed wall time, naming machine, corpus, thread
count, baseline and uncertainty. CPU time (including steal-free CPU), instructions, cache
simulation and RSS are diagnostic or resource outcomes, not substitutes for elapsed time.
A CPU-only win is a promising diagnostic, not an established wall-time speedup; explicitly
label missing wall evidence as unknown. Physical screens must measure paired elapsed wall
time at representative concurrency, not just CPU time. A credible primary wall regression
vetoes adoption regardless of CPU or memory savings; preserve the existing §2 secondary
trade-off rules and memory-gain admission with no primary wall loss. Do not rank or promote
research as a delivered speedup solely on proxy metrics. Use proxies to explain results
and select the next experiment, not to override measured elapsed performance.

**Research-to-production transfer is also in scope.** A promising standalone research
architecture with credible paid end-to-end gains and a material target-transfer risk must
advance to a bounded physical screen at research handoff, before substantial production
porting or further optimisation based on presumed transfer. The research author or next
participant owns the registered recipe, exact ready pin, evidence readback and disposition.
Do not require a production PR first. Research archive integration may proceed independently;
it is not a substitute for queueing the screen. Prioritise candidates by useful gain,
transfer uncertainty and the next engineering decision; do not screen every exploratory
primitive, failed hypothesis or minor variant. A known guard failure may justify a scoped
architectural screen, not production acceptance. Reuse compatible evidence at later production
admission only when the performance inputs and coverage remain applicable.

Immediate applications: #2391 (dense-anchor slab composition) and #2392 (direct MTF/OpenLF).
Prepare and queue short registered physical comparisons against their matched research
baselines using existing C5/C6 machinery, with affected primary/guard coverage and explicit
scope; preserve #2392's known secondary regressions. Do not duplicate a pending adequate run.
No new owner permission or separate infrastructure project is required.

For a default-path change materially affecting worker working sets, allocation/layout,
cache traffic, parallel walks, scheduling, dispatch or output assembly, require a bounded
physical transfer screen before production merge. For other changes record why transfer risk
is low; ordinary CI remains sufficient. Compatible candidates may share a screen only when
the exact combined inputs and attribution/repair decision are clear. Reuse applicable exact
input evidence; do not duplicate an existing adequate target run.

Register before data: exact candidate and base, affected primary corpora, representative
thread counts (include the affected scaling knee; 4/8/12 are a useful starting grid for
worker-layout changes), paired protocol, parity, validity, decision and expected duration.
Aim for 10–15 minutes where feasible, not a universal sample count or a new numerical
acceptance threshold. Use existing C5/C6 queue and review authority. Screen for credible
primary wall-time harm; a clear regression blocks integration pending repair or defer.
Invalid or materially inconclusive evidence is not a pass; choose the smallest justified
follow-up under the existing rules, not repeated runs to chase a pass. A short screen is
risk reduction, not proof of equivalence or a replacement for §1–2 or final release gates.

Agents own classification, registration, queueing, readback and disposition. No routine
owner approval, no new role, no interruption of running jobs, no extra spending authority.
Keep independent work moving while the screen is pending. Surface exact pins, ETA and
next action through existing frontier/workstation projections. Implement/reuse a shallow
paired recipe and regression tests through normal review; do not wait for new tooling if
an existing reviewed equivalent suffices.

### 2d. CPU time is a cost to weigh, not a production veto (owner direction, 13 December 2026)

**Aggregate CPU time beyond an experimental target is acceptable where a disproportionate,
statistically established elapsed-time gain outweighs it.** The standing acceptance rule in §2
is decided on elapsed wall time (and peak RSS); it has never carried a CPU-time limit. A
locally registered CPU bound, such as a 2% ceiling on aggregate CPU, is an auxiliary research
target under §2b. Missing it does not veto production admission when the candidate otherwise
meets §1–2. Spending more CPU to finish sooner is a legitimate trade for a parallel decoder,
whose users wait on elapsed time and throughput.

**Weigh, do not ignore.** A production assessment of such a candidate states, from complete
valid paired evidence on the named machine:

- the elapsed-time and throughput ratio on each primary corpus and thread count, with its
  95% interval. §2 rules 1–2 apply unchanged: at least one primary cell is faster beyond
  noise, and no primary cell is slower beyond noise. Neutral cells, whose interval includes
  parity, are acceptable; not every cell needs a gain;
- the additional aggregate CPU time, with its interval, at the same cells;
- the peak-RSS change at every cell (weighed under §2 rule 4);
- the effect on every other corpus and thread count, including any cell where CPU rises
  without a matching wall-time gain.

The gain must be disproportionate to the cost, judged on the paired intervals: at the cells
where both occur, the conservative end of the relative elapsed-time reduction (one minus the
upper bound of the wall ratio) clearly exceeds the conservative end of the relative CPU
increase (the upper bound of the CPU ratio, minus one). CPU increases in neutral cells, and
elsewhere, are weighed in the overall assessment, not an automatic veto; a CPU cost that is
widespread across cells without wall-time benefit weighs against the change. The integrating author records the weighing in the PR
and delta and owns it, as for the memory trade in §2 rule 4. There is no fixed exchange rate
and no new numerical CPU limit. A large CPU increase for a marginal wall gain, or a CPU
increase concentrated where the decoder gains nothing, is a reason to defer or narrow the
change (for example, by adaptive dispatch on observed properties), not to accept it by rule.

**Nothing else moves.** §1 (correctness, malformed-input behaviour, memory safety and B5,
reproducible evidence, green CI on the exact head), §2 rules 1–4 (primary gain, no primary
wall loss anywhere, bounded secondary wall losses, memory), §2c's physical-transfer screen and
the release gates in `docs/RELEASING.md` remain binding. Frozen experimental verdicts stand
(C2); a candidate stranded by a CPU target is preserved at its exact pin and goes through a
separate ordinary production admission, not a re-scoring of the old registration. This section
applies prospectively, from 13 December 2026.

**Motivating example.** Whole-output first-touch (`decode-parallel-prefault-output`, candidate
`0a276e1a`). The r1 i9 readback (#3255; paired geometric-mean ratios, candidate over base, with
95% intervals) found Wikidata at 10 threads 0.818× the base wall time [0.807, 0.828], about 22%
more throughput, for 1.0285× the CPU time [1.021, 1.036] against a registered 1.02 bound, with
VmHWM within +12.7 MiB. On the conservative ends that is a 17.2% wall reduction against a 3.6%
CPU increase. The same table also shows CPU rising where wall time does not improve, which a
production assessment must weigh and may answer by narrowing the route (the readback names a
size threshold):

- text, 4 threads: CPU 1.053 [1.031, 1.076], wall 1.016 [0.995, 1.037];
- `random`, 4 threads: CPU 1.031 [1.018, 1.044], wall 1.016 [1.007, 1.026];
- `random`, 10 threads: CPU 1.025 [1.003, 1.047], wall 1.024 [1.011, 1.037].

The `random` wall losses lie inside §2 rule 3; Wikidata at 4 threads is neutral (wall 1.008,
CPU 1.008). The r1 verdict stands. The candidate proceeds to production validation under this
section and §2b, which does not presume that it clears this section.

## 3. Statistical tests

The standing CI paired bench and sign test are pre-approved. A **new** test needs one review of its statistics by a different agent from its author (formerly the Researcher's); a safety flag (B1/B5–B7) holds only its scope. When a test is shown unsound, it is replaced by a simpler sound one. It is never just dropped, and never kept on trust.

Prefer designs that are small and exact: paired runs, sign tests, a deterministic route check. Avoid large replicated programmes.

## 4. Investigations

Every experiment names the integration decision it will settle, and when. An instruction-count result is followed promptly by a wall-clock measurement. If the change is faster, it moves towards integration; if not, it is dropped.

Complete causal explanations are welcome, and they are not a precondition for merging a measured §1–2 gain. However, **every mechanism claim (cache residency, misses, mispredicts) comes with a counter prediction checked alongside the timing.** A time gain whose stated mechanism is absent from the counters is unexplained, not confirmed (and must not be relied on in downstream forecasts).

**Every paired research kernel or binary comparison confirms from the machine code that both arms were compiled with the same target features and that the hot loop is the intended one, before any result is reported** (e.g., `objdump -d` / disassembly check archived in the run bundle). This guards against silent target-feature mismatches such as the hill-climb session's K1 "-24.5%" baseline missing `#[target_feature(enable = "avx2")]`. It covers research comparisons, not release gates (see §1).

Composed forecasts carry the overlap correction in `research/cost-map/plan.py` (#3799), recalibrated as new composed readbacks land. Validate the single shared model on each corpus separately; fix misses by finding the missing physical term (often a block statistic such as run-length distribution), never by fitting separate per-corpus prices (a per-corpus correction factor is allowed only as recorded debt, with the gap named).

### 4a. Decision quality: the cost of evidence must match the decision (Louis, 19 November 2026)

**The rule:** any experiment costing more than **30 minutes of workstation time** must state three
things in its registration, before its data:
1. **The decision it changes.** Say what will be done on each outcome: pass, fail and
   inconclusive.
2. **The causal relevance of each condition it tests.** Name the mechanism by which the change
   could affect that measurement, and give the evidence for it (static path, routing census,
   deterministic counts).
3. **Why cheaper evidence won't do.** Cover the static, deterministic, CI and already-recorded
   evidence.

**Who is accountable:** the **registration's author** (formerly the Coordinator).
- Its independent reviewer (RULES O2) advises on statistical validity, and on correctness and
  safety where B1/B5–B7 apply (those findings bind their scope).
- The author decides whether the remaining uncertainty is worth the cost, and records why in its
  delta. A registration that satisfies every reviewer can still fail this test.
- When a review round raises an experiment's cost by more than half, the author re-asks the
  decision question before accepting the increase.

**Why this rule exists:** the open port (#630), 19 November 2026.
- *The first attempt:* its single registered attempt failed four guard point bounds, all on
  corpora that route no block to the new kernel. Its verdict, NOT ADOPTED, stands.
- *The successor (#635):* it then grew, through correct review rounds, from 65 minutes to about
  7 hours of i9 time, to measure layout-scale noise on code paths the change barely touches.
  No one asked what decision those hours would change. Louis stopped it.

**Causal-equivalence evidence:** for a corpus whose execution path the change leaves
demonstrably near-unchanged, the evidence is:
- **What it consists of:**
  - a static path analysis, quoting `file:line`;
  - a routing census showing the new route is not taken;
  - byte-identical output;
  - deterministic instruction, cache and branch counts (cachegrind) against the baseline.
- **What it settles:** the question of *mechanism*, so these corpora don't need per-cell
  powered wall-time guards. Any trigger is attributed in writing first.
- **What it does not replace:**
  - **a short pooled paired wall-time check on the same corpora.** A machine-level
    difference (code layout, an unused inline field, a new monomorph) is real deployed cost,
    so it is bounded in pooled form. A single cell clearly beyond the guard bound is still
    flagged.
  - **the usual guards where the new code executes:** correctness, memory, primary, held-out
    and sustained.
- **Its limits, stated in each use:**
  - Simulated counts aren't native timing.
  - Zero routing is not "identical": the scratch, layout and fallback checks still differ.
  - The pooled wall check has less per-cell power than a powered per-cell design. It is
    proportionate when, and only when, the causal analysis finds no mechanism specific to
    that cell.
- **When it applies:** from 0.5.7 on, prospectively. **It never converts an earlier failed
  registration:** the open port's first NOT ADOPTED stands permanently.

## 5. History

- **Earlier verdicts stand as recorded.** #324's registered no-harm rule failed (`random` 1t +5.3%, `records` 1t +2.1% wall, run 3 of 42747668401), and that verdict is not relabelled.
- **#324 itself** is judged under this policy on its merged head's fresh CI bench.
- **Why the numbers are what they are:** the 5% and 10% tiers were chosen with #324's figures known, following Louis's statement that its trade-off is acceptable. They are not presented as blind.

- **29 November 2026 — narrow random exception:** the owner favours Wikidata and text over synthetic incompressible data. The 6% ceiling is an explicit policy choice made with #1567's results known, not a blind experimental threshold. #1567's original STOP (including its tighter secondary and memory criteria) remains immutable. A separate production admission may use the revised standing policy on a fresh current-master candidate under the normal exact-head evidence and safety gates, as with #324; no repeat of the old pinned experiment and no relabelling its verdict. Keep `records` and every other secondary corpus and its original policy limits unchanged. A causal explanation is optional if the new production admission passes.
- **13 December 2026 — CPU time as a weighed cost (§2d):** the owner set this with #3255's whole-output first-touch result known (Wikidata 10T wall 0.818, CPU 1.0285 against a registered 1.02 bound). It is an explicit policy choice, not a blind threshold, and introduces no numerical CPU limit or exchange rate. The r1 verdict remains immutable; a separate production admission may use §2d.
- **14 December 2026 — peak RSS as a weighed resource cost (§2 rule 4):** the owner set this with #3255's whole-output first-touch result known (Wikidata 10T wall 0.818; peak RSS +11–14%, about 3–4 MiB, on `text` 4T and `random`). It replaces rule 4's former accepted-by-rule path, which required a ≥5% primary gain in the same cell as the growth and growth at most twice that gain, and keeps the 64 MiB absolute line as the rule's boundary rather than a veto. It is an explicit policy choice, not a blind threshold. Frozen verdicts, including those decided on the former memory rule, stand; a separate production admission may use the amended rule.
- **20 December 2026 — Wikidata objective, breadth guardrails, asymmetric model screening, intrinsic routing, counter-backed mechanism claims, and overlap-corrected forecasts:** standing owner direction recorded verbatim in `docs/journal/decisions.md`. Paper pricing (`research/cost-map/plan.py`) may kill a candidate only on calibrated Wikidata wall time; guardrail corpora only flag risks decided by the i9 breadth run. Every mechanism claim carries a counter prediction checked alongside timing. Composed forecasts carry the overlap correction in `research/cost-map/plan.py` (#3799).
- **20 December 2026 — machine-code confirmation for paired kernel and binary comparisons:** standing owner direction recorded verbatim in `docs/journal/decisions.md`. Every paired kernel or binary comparison confirms from the machine code that both arms were compiled with the same target features and that the hot loop is the intended one, before any result is reported (motivated by the hill-climb session's K1 "-24.5%" baseline missing `#[target_feature(enable = "avx2")]`). Scoped the same day to research comparisons, not release gates.
