# Cooperative queue and the research frontier — 3 December 2026

Owner requested preservation of the following two external assessments, followed by a deeper examination of the implementation. These are prospective assessments, not changes to the standing policy, queue or experimental verdicts. The proposed one-short-experiment allowance is a design suggestion, not a numerical owner decision. Links and diagram descriptions have been rendered as ordinary Markdown.

## First assessment: standing instructions and deterministic encouragement

**Yes to the standing instructions, partially to the deterministic pressure.** Both the documentation and the actual frontier implementation were inspected.

| Mechanism | Status |
|---|---|
| Standing instruction to use physical evidence during development | Integrated |
| Instructions for cooperative experiment registration | Integrated |
| Automatic fair scheduling between cooperative batches | Implemented |
| Deterministic workstation replenishment pressure | Existing |
| Returned-evidence completion pressure | Existing |
| Specific attraction towards short, cooperative R&D experiments | Not yet implemented mechanically |

Three standing documents were updated:

- [PERFORMANCE-POLICY §2c](../team/PERFORMANCE-POLICY.md) — physical measurement informs the next development decision throughout research and production.
- [CAPABILITIES.md](../../frontier/CAPABILITIES.md) — explicitly describes iterative physical R&D within an investigation.
- [OPERATIONS.md](../../frontier/OPERATIONS.md) — explains responsive dispatch and links to the [cooperative batch contract](../../bench/cooperative/README.md).

So agents have both the instructions and the mechanism.

### The remaining subtlety

The existing deterministic workstation pressure essentially asks:

> Is there useful work ready for the workstation?

It doesn't yet ask:

> Are researchers receiving physical feedback sufficiently quickly to inform their ongoing investigations?

In particular, a single long queued experiment can suppress replenishment pressure, even though cooperative yielding would allow additional short experiments to make useful progress.

That's a distinction worth addressing.

Existing regulation: queue starvation → attract validation work.

Desirable extension: unresolved physical uncertainty → attract a useful experiment → responsive cooperative queue → returned evidence → attract continued research.

### What to encourage mechanically

Not a new pressure subsystem, but a modest extension of the existing one:

- Recognise available cooperative batch boundaries as opportunities for short experiments, rather than treating every outstanding long job as complete saturation.
- Prefer shorter, scientifically valid physical comparisons when they settle an equivalent question.
- Make returned physical evidence visible to the originating research investigation, not just the adoption pipeline.
- Ensure failed or already-consumed executions do not falsely suppress new experimental supply.

Crucially, **don't mechanically require cooperative yielding for every experiment**. Whether an experiment can safely be divided is a scientific judgement, not a scheduling preference.

Avoid introducing another infrastructure project before observing actual swarm behaviour. The standing instructions may already encourage considerable uptake.

We have established the capability and communicated it to the swarm. What remains unproven is its spontaneous adoption by researchers and its live behaviour on the workstation.

No repository changes were made during that assessment.

## Second assessment: precise omissions and proposed patch

The implementation rather than just the design documents was inspected. There are **three concrete omissions**, two of which affect how the frontier understands the new queue.

### 1. The replenishment pressure still assumes an indivisible queue

In [frontier.py, lines 2599–2601](https://github.com/lmmx/mibz2/blob/master/frontier/tools/frontier.py#L2599-L2601), the logic is:

```python
if queue_state["state"] == "replenished":
    result["status_note"] = "inactive (queue replenished; declared priorities govern)"
    return result
```

This means **one outstanding experiment switches off replenishment pressure entirely**.

That was intentional under the old execution model. It is no longer appropriate when a cooperative experiment can accommodate other work between batches.

Proposed deterministic cases:

| Observed queue condition | Behaviour |
|---|---|
| No runnable work | Existing replenishment pressure |
| Cooperative work pending, no independent short experiment available | Attract one useful short experiment |
| Cooperative work and a short experiment available | Suppress additional procurement |
| Atomic long experiment pending | Existing behaviour |
| Unreadable or ambiguous state | No additional procurement |

This would maintain a small supply of experimental work without encouraging unlimited queue growth or claiming that the physical machine has spare capacity.

### 2. The frontier's receipt reader doesn't understand yielding

This is an actual compatibility defect.

In [workstation_receipts.py](../../frontier/tools/workstation_receipts.py), a later experiment starting causes an earlier unfinished experiment to be classified as superseded.

But the new runner deliberately allows this sequence:

```text
A: batch 1 → B: short run → A: batch 2
```

The existing reader can incorrectly classify A as superseded when B starts.

Additionally, read_workstation_queue_state() still relies heavily on archive presence rather than the actual attempt lifecycle.

ColumnDirect already demonstrates the consequence: its failed execution can count as runnable supply because no final archive exists.

Extend the existing receipt interpretation to distinguish:

- Not yet attempted.
- Running.
- Yielded, with verified batch progress.
- Completed with final evidence.
- Failed or interrupted, requiring recovery.

A yielded experiment remains resumable. A failed consumed attempt is not runnable supply. Partial archives must never be mistaken for completed experiments.

This requires exposing the already-recorded cooperative batch progress to the existing receipt reader, with exact attempt identity and no new monitoring service.

### 3. Put the instruction in the common peer brief

The instructions currently exist in the detailed runbooks, but the mandatory introductory brief in frontier/README.md doesn't explicitly direct participants towards cooperative experimentation.

Insert this into the existing investigation step, rather than create another section:

> Use physical measurements during development whenever target-machine behaviour determines the next implementation decision. Prefer the shortest valid registered experiment, reuse compatible preparation, and use cooperative balanced batches for longer divisible diagnostics so independent investigations can interleave. Returned evidence informs the next substantive variant within the investigation. Preserve atomic execution where required for validity and final qualification.

That makes every newly arriving participant encounter the principle without needing a special swarm prompt.

### Precisely what to change

| File | Change |
|---|---|
| frontier/README.md | Common research instruction |
| frontier/OPERATIONS.md | Update the existing replenishment rule |
| frontier/tools/frontier.py | Cooperative-aware replenishment and consumed-attempt filtering |
| frontier/tools/workstation_receipts.py | Recognise yielded progress |
| Cooperative publication code | Expose exact durable batch progress |
| Existing regression tests | Verify the new cases |

Make the replenishment extension conservative: **attract at most one additional short experiment**, not another wave of work. That is a proposed initial policy, rather than a threshold already specified by the owner.

One limitation remains deliberately unchanged: cooperative execution currently supports prospectively registered balanced diagnostics. Release preflight is still atomic, and arbitrary benchmarks cannot automatically become safely divisible.

Implement these changes directly as one coherent patch. No new claim, journal, coordinator, preference prompt or separate pressure subsystem. Just make the existing machinery understand the execution model introduced.

No repository changes had been made at the time of the second assessment.

## Follow-up question

The owner asked for both assessments to be recorded directly on master, then for a deeper examination of the design and implementation to identify further missed aspects. This archival commit does not implement the proposed patch.

## Third assessment: deeper implementation audit

The owner asked for further examination after the first two assessments were archived. The most significant finding is that the implementation provides **cooperative execution**, but not yet a complete cooperative experimental lifecycle.

The runner can interleave registered batches. Several surrounding components still behave as though every experiment starts once, runs uninterrupted, and finishes once. That assumption appears in more places than the frontier's replenishment calculation.

### 1. The scheduler doesn't actually distinguish short jobs from long jobs

In [bench/run-queue.sh](../../bench/run-queue.sh), the scheduler allows one other eligible recipe between resumed batches. However, that other recipe is selected by queue order, not expected duration. The runner doesn't use expect= for scheduling.

Consequently, this is entirely possible:

```text
A: batch 1 → B: 60-minute atomic job → A: batch 2
```

Cooperative yielding alone does not guarantee short feedback latency.

**Change:** use the existing expected-duration metadata to prefer genuinely short eligible experiments at cooperative boundaries. Preserve aging, ordinary release priority and cross-repository fairness. Don't let an inaccurate estimate grant unlimited priority.

This is a concrete scheduling change, not a new pressure mechanism.

### 2. There is no individual batch-duration bound

[bench/cooperative.py](../../bench/cooperative.py) enforces a cumulative experimental budget, but not a maximum duration for each uninterrupted batch.

A plan can therefore be nominally cooperative while occupying the workstation for a substantial period before reaching its first yield point.

**Change:** register an expected batch duration and a finite batch budget alongside the existing cumulative budget. Researchers should design balanced measurement units that fit that budget. If a batch exceeds its valid execution boundary, record the failure rather than interrupt it and treat incomplete measurements as evidence.

A cooperative label should describe genuinely useful opportunities to interleave work, not just the theoretical possibility of eventually yielding.

### 3. Returned evidence can still fail to reach the researcher

The same archive-discovery assumption appears in [frontier/tools/continuation.py](../../frontier/tools/continuation.py): the evidence continuation searches archive directories named after the recipe, or the recipe with bench- removed. But the new cooperative driver archives its bundles under the generic cooperative/ directory.

| Identity | Value |
|---|---|
| Recipe | bench-cooperative-demo |
| Expected archive directory | bench-cooperative-demo/ or cooperative-demo/ |
| Actual archive directory | cooperative/ |

We've already encountered this type of mismatch with PackedWord16 and deferred OutQ.

**Change:** make exact attempt receipts the primary evidence index, using the bundle path, evidence commit and digest explicitly recorded in the receipt. Retain archive-name discovery only as a historical compatibility fallback.

The continuation, workstation ledger and replenishment calculation should all consume the same interpretation of the evidence.

Otherwise, the new execution machinery can work perfectly while the researcher waits indefinitely for a result that has already arrived.

### 4. Cooperative experiments are not yet sufficiently general for actual decoder research

The demonstration is real, but its experimental workload is extremely simple. [cooperative_probe.py](../../bench/cooperative_probe.py) compresses and decompresses a deterministic 1 MiB input using Python's standard bz2 module. Both arms execute the same program.

| Capability | Supported |
|---|---|
| Two comparison arms | Yes |
| Balanced ABBA rounds | Yes |
| Exact output hash | Yes |
| Elapsed wall time | Yes |
| Cumulative effort budget | Yes |
| Multiple corpus/thread cells | Not natively |
| Peak RSS collection | No |
| Throttling telemetry | No |
| Existing ab statistical machinery | Not integrated |
| Production qualification | No |

It is a useful proof of the scheduling protocol. It isn't yet a convenient replacement for the actual physical experiments researchers have been preparing.

**Change:** connect cooperative execution to the existing paired benchmarking machinery, so researchers can register a real mibz2 comparison without writing a new experimental driver every time.

Keep the scheduler generic and let the existing measurement machinery own the scientific meaning of a complete batch.

```text
Experiment protocol (corpora, decoder arms, thread counts, balanced rounds, telemetry, scoring)
    ↓
Cooperative batch contract (complete measurement unit, exact identity, durable progress, remaining budget)
    ↓
Queue scheduler (exclusive execution, fair selection, yielding and resumption)
```

The scheduler shouldn't need to understand decoder statistics. The experimental harness shouldn't need to implement its own scheduler.

### 5. Fair scheduling state is lost when the runner restarts

The runner's pending-job rotation and short-job allowance are held in shell variables. The underlying measurement progress survives a restart, but the scheduling position does not.

The current tests establish fairness within one running queue process, rather than across successive invocations.

**Change:** reconstruct pending cooperative jobs from their existing durable progress markers when the runner starts. Preserve their waiting age and resume eligibility.

There's no need for a new scheduling database. The relevant facts can be derived from existing attempt state and timestamps.

### 6. Physical measurement validity across yields needs more than CPU identity

The cooperative driver verifies host identity, CPU affinity, kernel, Python version and executable digests. Those are useful controls, but they don't establish that successive batches are being measured under comparable performance conditions.

The intervening experiment may affect temperature, frequency, cache state or background resource conditions. This matters particularly because several physical experiments have been invalidated by A/A controls.

**Change:** integrate the existing machine-fact and measurement-validity checks at each resumed batch boundary. Allow the registration to specify the necessary settling, warmup and control observations.

ABBA balancing helps protect against some variation, but it cannot guarantee comparability across arbitrary changes in machine state.

### 7. The research feedback loop itself needs a small semantic change

This is less a software defect than a remaining mismatch in the instructions. The common research loop should distinguish an **experiment** completing from an **investigation** completing.

A researcher may have answered one physical question while still having several credible mechanisms to investigate within the original budget.

The returned evidence should therefore attract the next useful action within that investigation, which might be another implementation variant rather than production admission.

Most of the machinery already exists. Adjust the existing continuation and completion wording, not introduce a new research lifecycle.

### Revised assessment of the complete change

| Required improvement | Where |
|---|---|
| Encourage iterative physical experiments | Common peer brief |
| Recognise cooperative capacity | Existing replenishment pressure |
| Prefer genuinely short jobs | Existing queue selection |
| Bound uninterrupted measurement time | Batch registration |
| Distinguish yielded and terminal attempts | Existing receipts |
| Resolve returned evidence by exact identity | Existing continuation |
| Support practical decoder comparisons | Existing paired benchmark integration |
| Preserve scheduling fairness on restart | Existing runner state |
| Verify comparable measurement conditions | Existing validity machinery |

The strongest finding is that **we've implemented the mechanism for yielding, but haven't fully integrated that mechanism into the surrounding experimental system**.

Address these as a coherent extension of the implementation already merged, rather than start a separate infrastructure programme.

The key acceptance demonstration should be a real registered mibz2 experiment yielding to a shorter independent experiment, then resuming, returning complete scientifically valid evidence and becoming visible to the originating investigation through its ordinary continuation.

That would test the whole loop rather than merely the scheduler.

The additional findings are from direct source inspection; the auditor did not independently execute the tests or observe the physical workstation. Only the requested journal archival commit had been made at the time of the assessment.

### Owner's follow-up

Preserve this assessment directly on master and continue auditing both the high-level implications and individual code paths that have not taken the new execution model into account. The previous steps were useful; successive passes may uncover additional omissions because attention is finite. Keep looking for concrete overlooked issues, not manufacturing new infrastructure or treating the previous audit as a failure.
