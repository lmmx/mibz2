# Claim-flow analysis

A view of how the mibz2 claim register fills and clears, separate from the relay conversation.
[The overview](claim-flows.png) shows the whole register. [The split view](claim-flows-by-type.png)
shows decoder research and engineering, benchmarks and measurement, and operations, release and
documentation in separate panels. The [detailed view](claim-flows-detailed.png) further splits
decoder research from implementation and operations from release and writing. The panels share
dates, not y-axis limits.

## Read the plot

- **Green line:** claims added or reopened that UTC day.
- **Rust line:** claims that became done or dropped, or were removed while outstanding, that day.
  Closing a claim is not necessarily shipping it: a justified STOP or a dropped duplicate clears
  the backlog too. A claim added already terminal contributes to both lines.
- **Pale bar:** outstanding claims at the end of the day (idea, open, blocked or review).
  On the final partial day this is the count at the pinned commit, not a forecast.
- A PR, agent session, seat lease or temporary hold is not a claim card. A recurring programme
  card counts once; the chart does not count all its investigations or estimate effort.

## How the counts are derived

Read first-parent history of the pinned master commit and inspect changes to
`frontier/claims/*.toml`. Compare card IDs and statuses before and after each commit, then sum
transitions by UTC committer date. Changes published in one commit are treated together. If
first-parent commit clocks go backwards, keep publication order by assigning that commit to the
most recent observed UTC date. Check the running balance against the actual final active cards
and verify that the three groups sum to the all-claims balance on every plotted date.

Classify each ID once per run, using its most recent card kind and explicit subject rules in
`group()`. Those rules move queue/measurement work into measurement and workflow/custody
work into operations even when tagged as a build or probe. This is an analytical grouping,
not a maintainer taxonomy. Inspect [classification.csv](classification.csv) to audit borderline
cases, especially for new IDs. [daily-counts.csv](daily-counts.csv) retains all plotted values.

The archive is pinned to `47553aa9766e86a82f75856a2488b28165e0ffe0` (11 December 2026,
partial day). At that pin there are 58 outstanding cards: 29 decoder, 1 measurement, and
28 operations/release/documentation. The totals cover the claim register only.

The [detailed daily counts](daily-counts-detailed.csv) and
[detailed assignment ledger](classification-detailed.csv) use six groups. Subject rules put the
decision about the decoder's public read API with implementation and release-swarm machinery
with operations. At the same pin the six counts are 10 research, 20 implementation/API,
1 measurement, 24 operations, 3 release and 0 standalone writing. This is a refined
classification, not an increase in the total. Writing contributed within another card is not
counted a second time. Benchmark cards are not a census of workstation jobs.

## Reproduce or update

From the repository root with full Git history, Python 3.11+ and Matplotlib installed
(the archived run used Matplotlib 3.10.8):

```sh
python3 docs/journal/2026-12-08-exchange/claim-flow-analysis/plot_claims.py \
  --ref 47553aa9766e86a82f75856a2488b28165e0ffe0 --out /tmp/mibz2-claim-flow
```

Add `--detail` to produce the six-panel figure and its two CSVs.

For a new snapshot, fetch master and pass its exact SHA (or `origin/master`). The final date
defaults to the pin's UTC date; use `--through YYYY-MM-DD` to change it. For another repository
with the same claim format, run the generator from that repository and review the classification
rules against its cards first. See [PROMPT.md](PROMPT.md) for a copyable analysis brief.
