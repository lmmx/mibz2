claim: depart-latency
by: claude-code
outcome: partial
evidence: docs/notebook/2026-12-24-depart-latency/; tests/test_swarm.py (DepartBatchTests); incidents 2026-12-24T091752Z-08caa6 and 2026-12-24T092700Z-c03fcc

**What was asked:** fix the minutes that `swarm.py depart` takes, by batching its per-ref git calls, with every check preserved (owner, 24 December 2026).
**What I found:** the process per branch is the smallest of three costs, 14 to 15 s for 6,277 tips. The unconditional fetch took 232 s of 247 s in a clone that had never fetched every branch. A blob-filtered clone fetched each absent tip separately, at about 0.6 s for each of 6,076.
**What changed:** `depart` now settles what it can from origin's live listing and the commits already in the clone, with batched queries. If that is not enough it fetches the likeliest few branches, then everything. All work on origin: about 0.5 s, or 1.3 s once `master` has moved on. One unpushed commit: 2.9 s with branches already fetched, 8.8 s in a blob-filtered clone. SWARM.md and independent-peers.md say when it fetches. Retiring a peer now does its own fetch.
**First review:** not fit at 15f1864e. A damaged local ref, a commit made during the fetch, and a branch naming a tag each passed as preserved. All three are repaired and tested.
**What's next:** independent review of the repaired head, then the merge and receipts for both incidents.
**Caveats:** one VM, mostly single runs. A full clone that has never fetched the branches and holds unpushed work still waits for the whole fetch, about four minutes. Which cost each incident's checkout paid is not known.
**Incidents:** none
**Utility:** 2 | a clean departure fits in an ordinary command limit
