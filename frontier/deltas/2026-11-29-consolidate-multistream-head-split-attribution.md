claim: multistream-head-split
by: claude
outcome: done
evidence: master 8904c6a9; frontier/deltas/2026-11-29-synthesise-38.md (flag, read on aa32a836); #1624 (4e9e94f2, the earlier narrowing); examples/stream_split_oracle.rs (prints walls only); examples/occupancy.rs (traced `parallel_with` timeline, `--features trace`)

**What was asked:** take one. The release claim and #1540's CODE RED deadlock were both already held (the latter by `consolidation-lease-base-relief`, taken a minute before my duplicate card, which I withdrew unpushed). Consolidation is ELEVATED, so I took `multistream-head-split`, the top candidate, which still carried synthesise-38's flag.
**What I found:** the flag's main complaint, the stale "text is scanner-bound" premise, was already corrected by #1624 (16:43Z). Pass 38 read master aa32a836, which predates that, so the premise half is discharged. One request remains uncarried: record `wall - max(S, W/k)` so a PASS divides between scan and lifecycle. It is not obtainable with the tools the claim names. The oracle prints walls only, and `ab.rs`'s `thread_cpu` reads 0 or 10 ms on the preflight's text cells (pass 38, finding 1), against S = 20-36 ms.
**What changed:** one dated paragraph in the question. Per corpus, the recipe adds one traced `examples/occupancy.rs --features trace` pass at each `decode_parallel(c - 1)` thread count, records traced S and W/k, and reports L beside each split ratio. The gate stays on untraced walls. Status `open` and P3 are unchanged, as are the stop test and done_when (C2).
**What's next:** the taker freezes the recipe (oracle grid + `decode_parallel` k = 1..9 + traced occupancy cells), gets its independent read and queues it. The queue currently holds only `bench-release-scaling`.
**Caveats:** I did not run occupancy on a multistream file. Its trace marks assume the shipped scanner. A multistream file is a single `parallel_with` decode there, so this should hold, but it is unverified.
**Addresses:** 2026-11-29-synthesise-38.md
**Incidents:** none
**Utility:** 2 | makes the attribution pass 38 asked for measurable at text scale before the recipe freezes, and discharges a stale consolidation flag
