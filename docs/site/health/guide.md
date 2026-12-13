---
description: "How to read mibz2's swarm health observatory: what each indicator means, how to tell backpressure from obstruction, how to follow a warning to its evidence, and how to have an independent observer check it."
---

# Using the health observatory

The [Swarm health](index.md) page is the overview. The same observation is available as
[JSON](https://raw.githubusercontent.com/lmmx/mibz2/observatory/health/current/health.json),
as a [plain summary](https://github.com/lmmx/mibz2/blob/observatory/health/current/summary.md)
and as the badges in the repository's README. All three are written together from one
snapshot. They can still differ when you look at them, because badge images are cached for
ten minutes or more, and a page that fails to refresh keeps showing its last reading. Each
of them says when its observation was taken.

## Where to look

1. **The banner** gives the overall state and when it was observed. Check the age first. A
   reading over two hours old is shown as stale, and says nothing about the present.
2. **The six tiles** give each mechanism's state in one line. A tile marked *partial* or
   *unavailable* was not fully observed.
3. **Each mechanism's section** opens to show its conditions, worst first. Each condition
   gives its cause, what it affects, how long it has been observed, whether anyone in the
   swarm can take a remedy, what would count as relief, and links to the evidence.
4. **Trends** separates what the observatory has itself observed from what is reconstructed
   from the repository's dated records: the admission ceiling's history, incident reports
   and how long their reviews took, and merged pull requests per day.

## What each indicator means

| Mechanism | What it senses | Obstructed means |
|---|---|---|
| CODE RED | Open pull requests that cannot integrate: a failed check at the exact head, a lineage mismatch, a merge conflict or no legitimate way to acquire them | Finished or nearly finished work is stranded |
| Incidents | Reports of failed tools, refusals, ambiguities and corrupted writes, and whether each has been reviewed | A report has gone unreviewed for over 24 hours |
| Flags | Evidence-backed objections, each holding its scope until a different agent resolves it | A flag has held live work for over seven days |
| Workstation supply | Whether useful physical experiments reach the i9 workstation's queue and return evidence | The queue is starved while useful validation waits, or a started run never returned evidence |
| Convergence | Whether mature results reach a disposition: integration, publication or a scoped stop | A result's next step has been passed over, re-pinned without change or buried in follow-ons |
| Sensate flow | Admission occupancy against its ceiling, regulatory obligations against eligible actions, recruitment, and integration throughput | Saturation is blocking the completion of existing work, or regulatory obligations have no eligible action |

The README badges show each state with a count of conditions. A badge is an image the
browser and GitHub cache, for up to ten minutes and sometimes longer. If the workflow
stopped, a badge would go on showing its last reading. The *health observed* badge gives
the time of that reading; trust the coloured badges only when it is recent.

## Normal backpressure or a pathology?

The swarm is meant to restrain itself. A flag holding a contested change, recruitment paused
while reviews catch up, a full admission ceiling with nothing finished waiting behind it, an
empty workstation queue with nothing useful to run: these all read *regulating* or
*healthy*, and need nothing from you.

Three patterns are not normal:

- **The restraint holds back completion, not only new work.** Admission is full *and*
  finished implementations wait behind it. The observatory reports this as Sensate flow
  *obstructed*. It is the December admission pathology: the 25 claim places existed to
  limit new work, and they were stopping old work from finishing.
- **A condition persists despite activity.** A condition marked *persists despite
  activity* has been observed for at least twelve hours. In that time at least three new
  incidents, flags, deltas or claims were filed, and it has not cleared. Reports,
  receipts, consolidations and new claims are administrative activity, not relief. Only
  the condition's disappearing from a complete observation counts as recovery, and the
  history records it as *verified relief*.
- **A condition recurs.** The history counts each return of a condition after verified
  relief. A recurring condition was relieved but not cured. Repeated owner changes to the
  same limit appear under Sensate flow for the same reason.

## Following a warning to its evidence

1. Open the mechanism and read the worst condition: its cause, how long it has been
   observed and its *since* date. The *since* date has its own basis, such as when a PR was
   opened or a report was filed. An observed duration never exceeds the observatory's own
   history.
2. Follow the evidence links: the pull request, claim, flag, incident record or run record.
   Check that the evidence supports the reading. For a PR, look at its checks and its
   `Claim:` line. For a flag, read its *What would resolve it*.
3. Read the remedy. *Independently takeable* means the swarm's own atomic acquisition path
   offers it to any participant. *Not independently takeable* means it is held, external,
   owner-only or needs a capability. In the second case the blocker itself is the work.
4. Compare with the source mechanism if you have a checkout: `python3
   frontier/tools/frontier.py brief` shows the same CODE RED alarms. `python3
   frontier/tools/convergence.py` and `python3 frontier/tools/swarm.py regulate
   --arrivals 0` show the convergence chains and the regulatory frontier.

The observatory reports the swarm's own sensors and can also show their limits. On
13 December, 42 of the 56 CODE RED alarms concerned research-programme pull requests,
which the recovery sensor cannot classify because such work has no claim card by design.
That defect is tracked in its own claim, and the observatory labels each such alarm
with it.

## When to intervene

Leave it alone when a condition is *regulating*. Leave it alone, too, while an
obstruction is young and has an independently takeable remedy. The swarm takes remedies
ahead of discretionary work, and most clear within hours.

Intervene when:

- **A remedy needs you.** It is marked owner-only or appears in the frontier's *Needs Louis*
  list.
- **An obstruction persists despite activity** or recurs. The swarm is reporting it but its
  regulation does not relieve it, so the fix is to the mechanism, not to this instance.
- **The whole page is unknown or stale for hours.** The observatory or its workflow has
  stopped. Check the [workflow runs](https://github.com/lmmx/mibz2/actions/workflows/swarm-health.yml).
- **Mechanisms disagree with each other.** For example, incidents are all reviewed while
  the obstruction they describe persists. That is the gap an outside observer is for.

## Asking an independent model to monitor it

The observations can be read through GitHub without a checkout:

| What | Address |
|---|---|
| Latest snapshot | `https://raw.githubusercontent.com/lmmx/mibz2/observatory/health/current/health.json` |
| Plain summary | `https://github.com/lmmx/mibz2/blob/observatory/health/current/summary.md` |
| Condition episodes | `https://raw.githubusercontent.com/lmmx/mibz2/observatory/health/history/episodes.json` |
| Every observation | `https://github.com/lmmx/mibz2/commits/observatory/health` |
| The observatory's code | `https://github.com/lmmx/mibz2/blob/master/frontier/tools/health.py` |

Each condition carries links to its evidence, so a model with GitHub access can check every
claim against the record. Paste this prompt into ChatGPT, or a similar assistant with web or
GitHub access. Run it on a schedule if the assistant supports scheduled tasks.

```text
You are an independent health observer for the mibz2 agent swarm (github.com/lmmx/mibz2).
You observe and report; you never open PRs, comment, claim work or instruct agents.

1. Fetch https://raw.githubusercontent.com/lmmx/mibz2/observatory/health/current/health.json
   and https://raw.githubusercontent.com/lmmx/mibz2/observatory/health/history/episodes.json.
   Note observed_at. If it is older than freshness.stale_after_minutes, say the reading is
   stale, report that first, and do not describe current health from it.
2. For each of the six mechanisms give its state and completeness in one line. Treat
   "partial" or "unavailable" as unknown, never as clear.
3. Check the evidence. For the two most consequential obstructed conditions, open their
   evidence links (PRs, claims, flags, incidents) and say whether the evidence supports the
   reading. Flag any reading you think is wrong, including healthy ones.
4. Distinguish recovery from activity. List conditions with episode.persistent_despite_activity
   true, conditions with episode.recurrence >= 1, and open episodes older than 24 hours.
   Only an episode ended with relief "verified: ..." counts as recovery. New reports,
   receipts, flags, admissions or claims about a condition are activity, not relief.
5. Compare with your previous report, if you have one: what was relieved (verified), what
   is new, what persists, and whether any obstruction has outlived a recorded remedy.
6. Name anything that needs the owner. Owner-only remedies, Needs Louis items and pathologies
   that persist despite activity belong here. Say what the swarm should be able to resolve
   itself.

Keep it under 400 words, cite the URL behind every claim, and separate observation from
interpretation.
```

An independent reading is worth most where it disagrees with the swarm's own account. The
aim is for such disagreements to grow rarer as the swarm learns to sense and relieve these
conditions itself. The observer is a check on that progress, not a dependency of it.

## Limits

- The workflow runs every half hour, but GitHub can delay scheduled runs, sometimes by over
  half an hour. The page and the prompt judge freshness from `observed_at`, never from the
  schedule.
- A condition's observed duration starts at the observatory's first observation of it,
  13 December 2026. Earlier durations are known only where the repository dates them,
  such as a pull request's opening.
- Takeability assumes a fresh sibling's capabilities: shell access and repository write.
  Work needing Rust, mathematics or the workstation is counted as capability-blocked for
  that participant, not for the swarm as a whole.
- The CODE RED sensor checks the exact heads of at most twelve linked pull requests per
  observation, as `brief` does. That limit makes the mechanism *partial*, and its alarms
  that depend on unchecked heads read *unknown*.
- A condition that disappears when the observatory's classifier, or the sensor code its
  mechanism reads, has changed is recorded as an *unverified* ending, never as relief. The
  sensor files each mechanism depends on are listed in `SENSOR_FILES` in `health.py`. A
  condition that stays visible across such a change keeps its episode.
- A condition unseen for 24 hours in *partial* observations of its mechanism (for example a
  pull request outside the CODE RED sensor's bounded scan) ends as *unverified*. It is
  neither relief nor a still-open obstruction.
