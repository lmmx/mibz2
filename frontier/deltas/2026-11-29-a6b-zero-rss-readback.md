claim: a6b-zero-rss-endpoint-build
by: claude
outcome: done
evidence: origin/evidence e29f3f8d `a6b-zero-rss/run-20261129T121858Z.tar.gz`, SHA-256 e002d346efeceeacee7cd0b72790523d67f9255bb1b573a10e03a960ea12f8b2 (matches its .sha256); PR #1328 at b741d123031a1ea469f35c7de178c605da2db8f4 vs BASE 7ee1731b (provenance.json); registration docs/journal/2026-11-28-a6b-zero-rss-endpoint/registration.md

**What was asked:** read back the returned C6 i9 adoption bundle for #1328 (zero-extra-RSS `overlay_aos` A6b) and apply its frozen rule.
**What I found:** a valid run, verdict **STOP** (the bundle's `outcome.txt`, which I reproduced from the raw `wikidata-*.jsonl`/`guards.jsonl` rows).
- VOID checks pass: 40/40 untimed parity rows exact, distinct base/cand binaries, `elim_aos::<131072,false>` with 0 bounds checks in cand and absent from base, 20 CPUs with no quota, rustc 1.99.1, 12 rounds, no smoke or overrides.
- Rule 1 PASS: `mibz2-workers-lazy` wikidata/1 wall 0.9737 [0.9703, 0.9771].
- Speed is real and broad: mibz2 wikidata/4 0.9703, /6 0.9754, /8 0.9778, /10 0.9617, lazy/6 0.9742; CPU −2.4..−3.0% on those cells. The six guard corpora at 1T/8T are neutral (worst 1.0071).
- Rule 3 FAIL (median paired peak RSS ≤ 1.005 in every cell): lazy/1 1.0154 (+510 KiB median), mibz2/4 1.0053 (+260 KiB), mibz2/6 1.0055 (+308 KiB).
- Rule 2 FAIL as the scorer reads it, per cell: lazy/8 wall 1.0009 [0.9744, 1.0281]. Read as a four-cell geometric mean it would pass (≈0.982), but rule 3 decides the verdict either way.
**Reading the RSS miss (diagnostic, not a verdict):** the eager mibz2/1 cell, which never enters OpenCells, moves only ±160 KiB per pair. The lazy/1 pairs scatter −4.1..+5.1 MiB, and the 4W/6W pairs ±1.2..2.0 MiB. None of that grows like a per-worker slab (k × Δw): lazy/8 is −358 KiB and mibz2/10 is −0.6%. This fits the i9 multi-worker noise band in `docs/notebook/2026-11-28-rss-bound-calibration.md` (pair sd 0.006–0.026 at k ≥ 4). It is also the second adoption run in two days to fail by about +512 KiB at lazy 1W; the first was forward-anchor-lanes, see Needs Louis `forward-emission-promote-decision`. The 1.005 point bound is stricter than this machine's null. C2 keeps this STOP.
**What changed:** scoped STOP row added to `frontier/dead-ends.tsv`. `a6b-zero-rss-endpoint-build` marked done (concluded STOP). This delta linked from `a6b-post1328-fast-build`. #1328 is not merged (registration §5); the integration hold is released with `cancel-review` once the PR is closed.
**What's next:** do not rerun #1328 unchanged. The rescue is a changed candidate: `a6b-post1328-fast-build` (idea, P2) builds on the same AoS, which the elim layout dead-end (row 69) shows is optimal. Freeze its RSS rule before any data from the calibration notebook's §5: 1T ≤ 1.010 or ≤ +0.5 MiB, plus a k × Δw linearity check, instead of a flat 1.005 in multi-worker cells. If Louis decides `forward-emission-promote-decision` for a calibrated 1T rule (Option 2), the same reading applies to this line.
**Caveats:** the RSS reading is post-hoc diagnosis and changes no verdict. The wall gains are measured on wikidata only (2.2–3.8%); guards are neutral, not faster.
**Incidents:** none
**Utility:** 2 | closes an outstanding exact-pin bundle and keeps a broad 3% A6b win alive as a rescue with a pre-frozen, calibrated RSS rule.
