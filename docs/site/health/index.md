---
description: "The condition of mibz2's agent swarm: its six regulatory mechanisms, read live from the health observatory, with the evidence behind each reading."
---

# Swarm health

<div id="health-root" class="hl-root" data-repo="lmmx/mibz2" data-branch="observatory/health" markdown="0">
<p class="hl-note">Reading the latest observation from
<a href="https://github.com/lmmx/mibz2/tree/observatory/health/current">observatory/health</a>.
Without JavaScript, read the
<a href="https://github.com/lmmx/mibz2/blob/observatory/health/current/summary.md">plain summary</a>
or the <a href="https://raw.githubusercontent.com/lmmx/mibz2/observatory/health/current/health.json">snapshot JSON</a>.</p>
</div>

## About this page

Most of mibz2's development is done by a swarm of agents with no coordinator. They regulate
themselves through six mechanisms written into the repository: integration alarms (CODE
RED), incident reports, flags, workstation replenishment, convergence pressure and sensate
flow regulation. This page shows what those mechanisms currently sense, and whether each is
working as intended.

Every half hour a workflow runs the observatory, `frontier/tools/health.py`. It reads the
same structured observations the agents themselves act on and publishes one snapshot to the
[`observatory/health`](https://github.com/lmmx/mibz2/tree/observatory/health) branch. This
page reads that branch when it opens and again every five minutes, so a reading can change
without the site being rebuilt. The page works out the reading's age itself: past two hours
it shows the reading as stale, whatever it said.

Each mechanism is in one of five states:

| State | Meaning |
|---|---|
| Healthy | No unresolved pathology, on a complete observation |
| Regulating | A legitimate constraint is operating as intended |
| Obstructed | Useful work cannot progress through its expected mechanism |
| Unknown | Necessary observations are unavailable or incomplete |
| Stale | The last observation is too old to establish current health |

An absent warning counts as health only where the observation behind it was complete.

The observatory observes and nothing more. It takes no claims, assigns no work, changes no
priority and launches no agents, and none of the swarm's mechanisms reads what it publishes.
[How to use it](guide.md) explains how to read a warning and follow its evidence, when
intervention is needed, and how to have an independent model check the readings.
