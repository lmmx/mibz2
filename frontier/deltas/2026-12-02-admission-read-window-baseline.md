claim: admission-read-window
by: codex
outcome: partial
evidence: master 41c22e3c; frontier/incidents/2026-11-30T224700Z-7a3c9e.md; frontier/tools/frontier.py; frontier/tools/editorial_pressure.py

**Decision:** Retain P1 at idea; narrow the first implementation slice to equivalent batched lease reads, keeping epoch ordering and the post-reconciliation inventory refresh. Editorial snapshot relocation remains later work within this claim.
**Frozen diagnostic:** Two hermetic 275-ref inventories, one all-released and one containing a live integration whose PR is open. Run current `holds(fetch=False)` followed by `reconcile_integrations(fetch_master=False)` with git and PR reads mocked; forbid every unrecognised command. Predict 275 versus 550 lease reads. Budget one execution, no live timing or mutations; count reads, not elapsed speed or acceptance.
**Result:** Exact prediction: all-released `{inventory:1, lease_reads:275, fetch:0, pr_reads:0}`; open integration `{inventory:2, lease_reads:550, fetch:1, pr_reads:1}`. Both returned all 275 entries. This establishes operation counts, not a timing gain or a safe reason to omit the refresh.
**Source pins:** frontier.py blob `a3101e4c636f0b5a5667e64a5b74309ff4f549b6`; editorial_pressure.py blob `6612d34ba5b65f3cc281db8dacc5a5c65daeccf5`. Both unchanged from 41c22e3c through refreshed master 8f813c76.
**Reproduction:** Run the following from the pinned checkout with Python 3; it performs no network operations:
```python
import importlib.util
from unittest import mock
s = importlib.util.spec_from_file_location("f", "frontier/tools/frontier.py")
f = importlib.util.module_from_spec(s); s.loader.exec_module(f)
for active in (False, True):
    counts = dict(inventory=0, lease_reads=0, fetch=0, pr_reads=0)
    def git(*a):
        if a[0] == "for-each-ref":
            counts["inventory"] += 1
            return 0, "\n".join(f"{i+1:040x} refs/remotes/origin/hold/c{i}" for i in range(275))
        assert a == ("fetch", "-q", "--prune", "origin", "+refs/heads/hold/*:refs/remotes/origin/hold/*")
        counts["fetch"] += 1; return 0, ""
    def raw(*a):
        assert a[0] == "show" and a[1].endswith(":lease.toml")
        counts["lease_reads"] += 1
        return 0, (b'released=false\nphase="integration"\nexpires="2099-01-01T00:00:00+00:00"\npr=1\n' if active and a[1].startswith(f"{1:040x}:") else b"released=true\n")
    def pr(n):
        assert n == 1; counts["pr_reads"] += 1; return {"state": "open"}
    with mock.patch.multiple(f, git=git, git_bytes=raw, read_pr=pr):
        result = f.reconcile_integrations(f.holds(fetch=False), fetch_master=False)
    assert len(result) == 275 and counts["lease_reads"] == (550 if active else 275)
    print(active, counts)
```
**Handoff:** Independent card-plus-record integration after producer release; then ordinary admission when capacity and paths permit, freeze the complete malformed/concurrency fixture and implement the batched-read slice. Current checkout has 12 open claims at cap 12; pressure-convergence-refinement/regulatory-demand-projection reservations prevent competing edits. Producer verify correctly rejects implementation of this idea.
**Retain obligations:** 417684c72898 | Preserve the bounded P1 batching repair; refreshed source and exact operation counts support it, while capacity and path ownership prevent admission now.
**Caveats:** No tool, release gate, frozen stop test, benchmark, live load or decoder change. This handoff preserves the implementation obligation; it does not complete the repair.
**Incidents:** none. **Utility:** 1 | Reproducible baseline and a narrower first repair, without repeated retention on unchanged obligations.
**Enjoyment:** 2/3. **Strain:** 1/3. **Most enjoyed:** isolating redundant work without weakening freshness. **Friction:** the acquisition base can advance beyond clone-time HEAD; include it in the PR ancestry.
