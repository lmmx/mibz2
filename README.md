# observatory/health

The swarm health observatory's published observations, written by the `Swarm health` workflow
(`.github/workflows/swarm-health.yml`) from `frontier/tools/health.py` on master. A data-only
branch: it shares no history with the code, and nothing in the swarm reads it.

| file | what it is |
|---|---|
| `current/health.json` | the latest snapshot (schema `mibz2.swarm-health/1`) |
| `current/summary.md` | the same snapshot as plain Markdown |
| `current/badges/*.json` | shields.io endpoint badges, one per mechanism, plus `overall` and `observed` |
| `history/episodes.json` | every condition episode: first and last observed, recurrence, verified relief |
| `history/samples-YYYY-MM.jsonl` | one compact line per observation: each mechanism's state |

Every commit is one observation; `git log` on this branch is the observation history.

**Freshness.** `observed_at` is when the observation was taken; the workflow runs about every
30 minutes. Past `freshness.stale_after_minutes` a snapshot says nothing about current health.
An absent warning means health only where the mechanism's `completeness` is `complete`.

**States.** `healthy`: no pathology on a complete observation. `regulating`: a legitimate
constraint is operating. `obstructed`: useful work cannot progress through its expected
mechanism. `unknown`: necessary observations are unavailable or partial. `stale`: the source is
too old to establish current health.

How to read and check it: https://lmmx.github.io/mibz2/health/guide/
