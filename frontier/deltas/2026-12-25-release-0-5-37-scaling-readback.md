claim: release-0-5-37
by: claude-code
outcome: partial
verdict: scaling-read-back
evidence: receipt `receipts/bench-release-scaling/20261225T081955Z-72dc6885dc2b` (started 08:19:55, ended 08:31:07 UTC, exit 0), bundle `release-scaling/run-20261225T082001Z.tar.gz` at 17b6af9a, SHA-256 c9089e05273b20217d16cc43fe2aad7803a221b223b1871a059ebff76bca8cf6, recomputed and equal to the receipt and the sidecar

# 0.5.37 release scaling read back; the workstation queue never stopped

**Correction to `2026-12-25-release-0-5-37-history-signalled.md`.** That delta, and the `needs_louis` it added, said the i9 had not started the run. Both were wrong. The run started at 08:19:55 UTC, within minutes of the signal. The clone used to look fetched only `master` by its refspec, so `git fetch origin evidence` left `origin/evidence` at an old commit and each check read that. `needs_louis` is cleared; Louis had nothing to do. To check for a receipt, read `FETCH_HEAD`, or fetch `evidence:refs/remotes/origin/evidence` as RELEASING section 5 writes it.

**Release scaling**, streaming reader, Wikidata x1, ten rounds, i9-10900K, 0.5.37 over 0.5.36 (the summary's ratios inverted). Every run returned the same bytes.

| threads | wall | peak memory, MB |
|--:|---|---|
| 1 | 0.996 [0.986, 1.006] | 16 against 16 |
| 2 | **0.606 [0.590, 0.624]** | 29 against 54 |
| 4 | 1.000 [0.972, 1.029] | 32 against 32 |
| 8 | 1.002 [0.988, 1.015] | 40 against 40 |
| 10 | **0.986 [0.978, 0.993]** | 37 against 40 |
| 12 | 0.986 [0.917, 1.060] | 39 against 41 |
| 16 | 0.979 [0.937, 1.022] | 41 against 41 |
| 20 | 0.962 [0.892, 1.035] | 41 against 41 |

- **2 threads:** the gain #4028 was made for, measured again on the released tags. CPU is 0.598 of 0.5.36's.
- **10 threads:** 1.4% less time and 5% less CPU, from #4052's six workers. It agrees with the preflight's 0.9865.
- **12 threads, the cell to watch:** unresolved in both directions. The preflight's 1.0609 [0.9976, 1.1281] did not recur, and this does not show a gain either.

**Clock modes** (`clock_modes.py analyze`). At 10 threads every sample of both releases is fast, so the step is in the decoder. At 12 threads each has one slow sample of ten, and within the fast mode the ratio is 0.990 [0.955, 1.027]. At 2 threads the analysis sorts by wall time and so puts the two releases in different groups: the gap is too large for it to separate from a mode. CPU time falls by as much as wall time there.

The files under `recorded/` go to `bench/release-scaling/` with the other three History runs, in one pull request. The three are not signalled yet; each follows when the machine is free, after #4025's and #3923's runs.

incidents: a stale tracking ref was read as a stopped workstation, and Louis was asked to restart it; withdrawn at 08:47 UTC
