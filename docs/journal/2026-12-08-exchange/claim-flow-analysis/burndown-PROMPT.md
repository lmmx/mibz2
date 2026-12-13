# Re-run a claim burndown report

> Choose a start and end on the first-parent history of the mibz2 default
> branch. Record both SHAs and their UTC timestamps. Plot Start, Added or
> reopened, Exited and End for each of the six claim categories. Keep the CSV
> alongside the figure. Verify start + added − exited = end. Count only
> top-level claim cards. Separately verify merges, hold releases, active peers
> and benchmark results. Do not count those as closures unless the claim
> register moved. Distinguish hardware results from queued or simulated work.

Run from a full clone with Python 3.11+ and Matplotlib:

```sh
d=docs/journal/2026-12-08-exchange/claim-flow-analysis
python "$d/plot_burndown.py" \
  --from 47553aa9766e86a82f75856a2488b28165e0ffe0 \
  --to 373ddfe45c738243d7d39e6dbfff2c7449e7a97e \
  --notes "$d/burndown-2026-12-11-notes.json" \
  --out /tmp/claim-backlog-balance-sheet.png
```

The category rules are shared with the daily plot. Each card uses its latest
classification in the interval for both endpoints, so relabelling is not work
done. A card added already terminal enters and exits in a single commit.
Switching between terminal statuses is not another exit.

This sample has 58 outstanding, zero added, zero exited.
[#2253](https://github.com/lmmx/mibz2/pull/2253) and
[#3013](https://github.com/lmmx/mibz2/pull/3013) landed without a recorded claim
closure. The optional milestone notes are separately verified observations,
not computed counts.

One classification detail: this window reads the pinned card kind directly.
It puts `fallback-walk-footprint` (kind `build`) under implementation.
The earlier historical export had it under research using an older kind
(`probe`), so those two rows are 9 and 21 here rather than 10 and 20.
The overall count stays 58.
