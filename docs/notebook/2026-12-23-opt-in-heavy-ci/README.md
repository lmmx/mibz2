# Heavy CI on request: the queue before, and what should change

*23 December 2026. The "after" half is added once the change has run for a comparable day.*

Every push to a pull request started the whole of CI, whether or not anyone meant to merge it. On 23 December that filled the queue of GitHub's hosted runners, and the jobs that signal the workstation waited behind it.

## Before

All Actions jobs created from 00:00 to 23:00 UTC on 23 December, from the API's own timestamps (`before.tsv.gz`, one row per job). A wait is `started_at − created_at`. Skipped jobs are left out. "No runner" jobs were cancelled, or were still waiting, before a runner took them.

| | jobs | no runner | runner min | wait p50 | p90 | p99 | max (min) |
|---|---:|---:|---:|---:|---:|---:|---:|
| all | 4,898 | 1,464 | 10,331 | 10.3 | 50.7 | 88.3 | 133.3 |
| pull requests | 4,236 | 1,317 | 8,739 | 13.0 | 52.2 | 88.9 | 133.3 |
| pushes to master | 503 | 113 | 1,331 | 1.1 | 37.7 | 68.6 | 94.0 |
| `run-signal.yml` (the workstation's) | 30 | 0 | 94 | 0.7 | 19.6 | 35.3 | 35.3 |
| macOS | 222 | 140 | 111 | 27.0 | 84.6 | 118.5 | 118.5 |

At 11:53 UTC 345 jobs were waiting at once.

Where the pull requests' minutes went:

| | heads | jobs | runner min |
|---|---:|---:|---:|
| light checks | 126 | 456 | 697 |
| heavy checks, heads that merged | 32 | 603 | 1,439 |
| heavy checks, every other head | 94 | 3,177 | 6,604 |

So 76% of the minutes tested heads that nobody merged.

## The change

A push runs the light checks. The `ready` label asks for the rest, for that exact head, and `coord.py checks` decides the merge from what ran there (`.github/ci_gate.py`). No check was dropped or moved to a schedule, and an earlier head's pass is never reused.

## Predicted, before it lands

On a day with the same pushes and merges:

- pull request minutes fall by at most 76%, from 8,739 to about 2,140. The real fall will be smaller: a head pinned for the workstation or asked for and then replaced costs its heavy checks too, and one more short job (`ready.yml`) runs per push;
- the median wait of a pull request job falls below 5 minutes, and the signal workflow's p90 below 5;
- macOS jobs that get no runner stay excepted, as before; with fewer requested, a larger share should get one than the 82 of 222 that did on the 23rd.

If the first two fail on a comparable day, opt-in was not the remedy, and a cache of earlier passes becomes worth pricing. Until then none is built.

## Landed

#3955 merged as bd5281b7 at 03:29 UTC on 24 December, at the head its last review found fit. One macOS job there was excepted: no runner took it.

What the change's own last heads showed, before it landed. They ran under the new workflows, since GitHub reads a pull request's from its merge with master:

- a push started the three light workflows and `ready.yml`, and nothing else;
- the label started the heavy ones at that head, and a second push withdrew it and cancelled those still going;
- the gate refused the head at each stage until the last check ended.

#3959 is the first pull request made after it landed: this page and a delta, so a research-only change. Its first head, 64fe494e, was judged by master's own gate.

| | what ran | runner min | the gate |
|---|---|---:|---|
| pushed | frontier, attribution, pre-commit, `ready.yml` | 6.7 | refused: 6 checks never requested, 23 omitted as out of reach |
| labelled | `check-commit`, `ledger`, `scope`, `changelog-policy`, recipe validation, `ready.yml` | 5.2 | passed: 9 validated, 23 omitted |

The decoder's tests, the wheels, the fuzzers and Python were all skipped. `check` failed once, because the description lacked its claim line. The gate called it failed until the same check passed. That repeat, set off by editing the description, cost another 4.7 minutes and is not in the table. On 23 December a pull request head cost 69 runner minutes on average (8,739 over 126 heads).

The queue itself cannot be compared yet. In the three and a half hours before the merge it was already quiet: the median wait of all jobs was 0.1 minutes and the 90th percentile 4.7. A quiet night after the merge would prove nothing.

## What a request still ran for nothing

*24 December.* Asked for, two small heads still ran far more than they could reach: #3999, one line of release declaration, ran 48 jobs, 20 of them recipe validation; #4000, a documentation update, ran 33. The causes and the repair are in the delta `2026-12-24-recipe-key-unread-paths.md`. `validator-reads.tsv` holds what it rests on: the files that each of the 18 validators with a live queue row at 37155579 opened, from an `strace` of the whole run (each passed), and which of the paths now left out of the key it touched. Only the one that copies the checkout touched any.

## Limits

One day, an unusually busy one. The comparison will not be controlled: the number of pushes and merges differs from day to day, so the "after" table must report them beside the waits. "Merged" is by exact head, so a head that was tested, reviewed and then rebased before merging counts among the others.

To repeat it:

```
python3 latency.py fetch 2026-12-23T00:00:00Z 2026-12-23T23:00:00Z before.tsv
python3 latency.py report before.tsv.gz
python3 latency.py merged before.tsv.gz
```
