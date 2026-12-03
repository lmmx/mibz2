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
