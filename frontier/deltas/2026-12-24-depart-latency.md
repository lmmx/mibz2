claim: depart-latency
by: claude-code
outcome: partial
evidence: docs/notebook/2026-12-24-depart-latency/; tests/test_swarm.py (DepartBatchTests); incidents 2026-12-24T091752Z-08caa6 and 2026-12-24T092700Z-c03fcc

**What was asked:** fix the minutes that `swarm.py depart` takes, by batching its per-ref git calls, with every check preserved (owner, 24 December 2026).
**What I found:** the process per branch is the smallest of three costs, 14 to 15 s for 6,277 tips. The unconditional fetch took 232 s of 247 s in a clone that had never fetched every branch. A blob-filtered clone fetched each absent tip separately, at about 0.6 s for each of 6,076.
**What changed:** `depart` now settles what it can from origin's live listing and the commits already in the clone, with batched queries. If that is not enough it fetches the likeliest few branches, then everything. All work on origin: about 0.5 s, or 1.3 s once `master` has moved on. One unpushed commit: 2.9 s with branches already fetched, 8.8 s in a blob-filtered clone. SWARM.md and independent-peers.md say when it fetches. Retiring a peer now does its own fetch.
**First review:** not fit at 15f1864e. A damaged local ref, a commit made during the fetch, and a branch naming a tag each passed as preserved. All three are repaired and tested.
**Second review:** not fit at 2f9f16a5. The new narrow fetch could overwrite a local branch in a clone that fetches into its own branches. Repaired and tested, with a crash on Unicode spaces in branch names.
**What's next:** independent review of the repaired head, then the merge and receipts for both incidents.
**Against the stop test:** it refuses any verdict that differs from the per-ref check's. Read literally, these differences break it; the notebook has each. Now passes, and is on origin: work the listing settles without a fetch; work under `master` or a same-named branch that moved on, in a clone tracking few branches; branches whose names crashed it. Either way, in rare histories with commit dates far out of order: both checks can call pushed work unpushed, on different histories. Now refused: a branch naming a tree or blob; and, a false alarm, a partial clone when origin cannot serve one of its branches. The third review (7b7b0865, fit to merge) found each new answer true or safer. The stop test is left as written, for the owner to judge.
**Caveats:** one VM, mostly single runs. A full clone that has never fetched the branches and holds unpushed work still waits for the whole fetch, about four minutes. Which cost each incident's checkout paid is not known.
The full fetch can still overwrite local branches in a detached clone configured that way, as it could before.
**Incidents:** none
**Utility:** 2 | a clean departure fits in an ordinary command limit
