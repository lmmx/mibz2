# The first 5.03 ms, with the CPU cost alongside

On the older i9 ×4 public first call, the paired controls account for
**3.21 of 5.03 ms per place** that went unoccupied on average. The
same changes required **2.91 ms more scheduled CPU per place**.
Mean time saved was 0.30 ms, with an interval spanning zero.
This is why an apparently removable gap can be expensive to close.

[Rule](COLD-RULE.md) at `1434b4c0a` ·
[Reader](cold.py) · [All calls by round group](cold.txt) ·
[Original contrasts and limitations](LIFETIME.md).
Run `python3 -B "$P/cold.py"`. This is the 0.5.35 i9 archive,
before the ranks changes. Keep it separate from the current-release
CPU limits and from elapsed stage sums on a still older build.

## Width ten, fresh ×4, default layout

Report ms per place. H = T − (U + K)/10 where T is the duration of
the call, U and K are user and system worker-ms. "CPU" includes
the user and kernel contributions. The first three rows describe
reductions. For instance, −2.72 in CPU means the second system
needed 27.2 additional worker-ms. The last two rows are levels.

| Where | User | Kernel | CPU | H [95% paired] | T [95% paired] |
|---|---:|---:|---:|---:|---:|
| Public less fresh staged A | −0.22 | 0.06 | −0.16 | 0.76 [0.41, 1.11] | 0.59 [−1.59, 2.78] |
| Keeping scratch S | −0.51 | 0.48 | −0.03 | 1.98 [1.73, 2.22] | 1.95 [−0.14, 4.04] |
| Keeping workers W | −2.62 | −0.10 | −2.72 | 0.48 [0.30, 0.65] | −2.24 [−3.90, −0.58] |
| Remaining SW call R | 110.82 | 25.16 | 135.98 | 1.82 [1.66, 1.99] | 137.81 [136.12, 139.49] |
| **Public call** | **107.47** | **25.60** | **133.07** | **5.03 [4.81, 5.25]** | **138.11 [136.77, 139.44]** |

These rows close exactly before rounding. For S, take half the
scratch contrast with fresh workers and half with retained workers.
Treat W symmetrically. This shares the interaction equally. A also
includes setup and route differences. S includes the deferred cost
of freeing storage. W includes launching the pool on the first call,
its communication, per-decoder locks and changes to exit. Do not
map it directly to the one-call [T test](T-CHECKS.md). The residual
can include ordinary dispatch, final blocks, scheduling and clock
edges. It does not identify them individually.

## Paired controls across files and layouts

D here is the 1,200-block distinct prefix. Use 12 default and 8
JCC32 rounds. Shares are ratios of mean H. Each interval uses the
full paired contrast in each round, accounting for covariance. These
are individual 95% t intervals. They cannot be added.

| First call | H | A | S | W | R | Share A+S+W | (A+S+W) − R for H | T saved [interval] |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| ×4 default | 5.03 | 0.76 | 1.98 | 0.48 | 1.82 | 63.8% | 1.38 [1.05, 1.72] | 0.30 [−1.72, 2.32] |
| ×4 JCC32 | 5.15 | 0.90 | 1.81 | 0.58 | 1.86 | 63.9% | 1.44 [1.06, 1.81] | 1.32 [−3.89, 6.53] |
| D default | 7.88 | 1.00 | 3.85 | 0.45 | 2.58 | 67.3% | 2.73 [2.00, 3.47] | 4.59 [0.97, 8.20] |
| D JCC32 | 7.71 | 0.73 | 4.33 | 0.34 | 2.30 | 70.1% | 3.10 [2.48, 3.73] | 4.99 [2.75, 7.22] |

S is the largest H reduction in all four cells. All eight paired
lower endpoints for S−A and S−W are positive. W costs additional
scheduled CPU and increases mean T in all four. The effect on H
alone is uncertain on D JCC32. R lies between zero and public H
in every matched group, including on repeat calls.

On calls 2–6 the switches cover 75–77% of mean H. Mean ×4 R is
1.10 ms in both layouts. A is small at 0.19 and 0.20 ms. The
default ×4 A difference in wall is −0.014 ms despite lower H.
Retaining destination pages is a separate intervention excluded
from every row here. Retaining scratch and workers after return
also changes lifetime. These figures diagnose the old fresh call
without claiming that its costs can disappear under the public API.

All 50 checks held. The saved marginal differences already implied
several of the point predictions. The additional evidence is the
joint intervals, residuals, and comparisons across round groups.
