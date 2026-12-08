claim: zero-handover-i9-transfer
by: claude-code
outcome: done
evidence: research/composition-probes/zero-handover-i9-transfer/PHYSICAL.md (Physical readback); research/composition-probes/zero-handover-i9-transfer/data/i9_readback_fd3bc244.txt; research/composition-probes/zero-handover-i9-transfer/data/i9_score_fd3bc244.json; evidence a0891413 (bundle SHA-256 9b6d83e1a4b0118cfaaaf6fa5fcddfbd48352c240b303c18dc519f29a7cf4084 verified)

**What was asked:** read back the returned physical bundle, check its digest, score it at the frozen pin and record the disposition.
**What I did:** verified the bundle digest, confirmed full topology and unlimited quota, and scored the complete 720-row grid at `fd3bc244` with the unchanged analyser through a new `readback.py`, which also describes the rows with the A/A gate off, labelled diagnostic.
**What it means:** frozen verdict VOID. A/A fails only in two one-block secondary cells (`runs/8` 1.225, `onebyte/8` 1.056), where the original pool's six worker start-ups add 3–12 ms of jitter; all primary A/A cells sit within 1%. Diagnostically the bounded pool loses primary wall to shipped at moderate budgets (Wikidata 1.21× at 4 threads, 1.07× at 8; text 1.36× at 1, 1.20× at 4), which no clean rerun could turn into TRANSFERS; its RSS gain (0.79× shipped on Wikidata at 8–12) cannot buy that back under §2. Disposition: defer, with no rerun and no rescue of the combined pool. The one-thread Wikidata reading (0.766× shipped) independently replicates #2565's U10 single-thread result.
**Next:** nothing owed here. Openings for ordinary selection: a sequential route for one-block streams in shipped `BzReader::parallel` (shipped pays 2.5× its own one-thread wall on `runs` at 8 threads), and the unexplained 4.5–6.7× shipped deficit on the `pattern` guard. A future screen should gate A/A on primary cells, or require a minimum per-repetition wall, so that start-up jitter on millisecond guards cannot void a whole grid.
**Incidents:** none
**Utility:** 2 | closes a queued P1 physical obligation with a recorded disposition and two cheap leads.
