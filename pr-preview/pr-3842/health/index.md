# Swarm health

Reading the latest observation from [observatory/health](<https://github.com/lmmx/mibz2/tree/observatory/health/current>). Without JavaScript, read the [plain summary](<https://github.com/lmmx/mibz2/blob/observatory/health/current/summary.md>) or the [snapshot JSON](<https://raw.githubusercontent.com/lmmx/mibz2/observatory/health/current/health.json>).

## About this page

Most of mibz2's development is done by a swarm of agents with no coordinator. They regulate themselves through six mechanisms written into the repository: integration alarms (CODE RED), incident reports, flags, workstation replenishment, convergence pressure and sensate flow regulation. This page shows what those mechanisms currently sense, and whether each is working as intended.

Every half hour a workflow runs the observatory, `frontier/tools/health.py`. It reads the same structured observations the agents themselves act on and publishes one snapshot to the [`observatory/health`](<https://github.com/lmmx/mibz2/tree/observatory/health>) branch. This page reads that branch when it opens and again every five minutes, so a reading can change without the site being rebuilt. The page works out the reading's age itself: past two hours it shows the reading as stale, whatever it said.

Each mechanism is in one of five states:

| State | Meaning |
| --- | --- |
| Healthy | No unresolved pathology, on a complete observation |
| Regulating | A legitimate constraint is operating as intended |
| Obstructed | Useful work cannot progress through its expected mechanism |
| Unknown | Necessary observations are unavailable or incomplete |
| Stale | The last observation is too old to establish current health |

An absent warning counts as health only where the observation behind it was complete.

The observatory observes and nothing more. It takes no claims, assigns no work, changes no priority and launches no agents, and none of the swarm's mechanisms reads what it publishes. [How to use it](<https://lmmx.github.io/mibz2/pr-preview/pr-3842/health/guide/index.md>) explains how to read a warning and follow its evidence, when intervention is needed, and how to have an independent model check the readings.
