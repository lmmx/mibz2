claim: cooperative-rd-lifecycle
by: claude-code
outcome: done
evidence: receipts/bench-coop-policy-paired/20261203T200108Z-2fceb6690fcb/, receipts/bench-coop-workers-knee/20261203T200216Z-2fceb6690fcb/, receipts/bench-coop-policy-smt/20261203T235610Z-2d6c5edf68e3/ (origin/evidence); research/explorations/coop-policy-paired/, research/explorations/coop-workers-knee/; #2477, #2478

**What was asked:** with the owner's runner restarted, verify that the comparison resumed, interpret the physical results, run the evidence-informed follow-up and complete the acceptance (LIFECYCLE.md §9), then conclude the migration.
**What I found:**
- *Lifecycle, live.* The comparison archived batch 0 at 20:02:05Z and yielded to the knee, which returned its final evidence at 20:02:41Z. A restarted runner, with a new waiter log, resumed the same attempt at 23:23:19Z. Batches 1 to 3 and the final evidence followed, exit 0, with the regime unchanged across the restart.
- *Readback and validity.* The three `evidence:` continuations resolved to final bundles, never partial ones. Each bundle's sha256 was checked and `verify_grid` accepted all three grids, each with one output hash. The variant ready tag landed at 23:55:58Z and the live runner took it at 23:56:10Z, two batches in under two minutes. The investigation has spent 127.7 s of its 4800 s.
- *Physics, diagnostic only.*
  - The default as built on the i9 beats untuned `Plan::Workers` by 1.40× at 4 threads, through its lazy kernel and wider window, at half the RSS. From 10 to 20 threads its lead is only 5 to 18%, and at 14 and 20 threads 8 rounds cannot separate it from parity.
  - Teams of two lose in every cell. Their wall is lowest at about one thread per physical core and grows about 11 ms and 0.5 to 0.7 CPU-seconds per added team, with no step from 12 to 20 threads.
  - The knee's same-sign gap at 10 and 20 threads means the plans' ordering does not depend on SMT sharing; the size of the gap does.
**What changed:**
- #2477 cleared the satisfied `needs_louis`.
- #2478 recorded both readings, the knee finding and the variant `bench-coop-policy-smt` (chosen by the frozen rule from the 20-thread default/coop2 cell, narrower thread grid) and queued it.
- This change records the variant's reading and the comparison's findings, marks LIFECYCLE §9 performed and the claim done, and adds a blog idea card for the outside-reader news.
**What's next:** nothing for the migration, which is complete and needs no further infrastructure. Research could pick up the conjecture in `coop-workers-knee/findings.tsv`: a team-wait profile separating spin cost from SMT port contention.
**Caveats:** Wikidata x1 (~50 ms walls), unpinned, with 8 to 16 rounds. These are diagnostics, not production evidence, and nothing is adopted.
**Incidents:** none. The first CI run of #2477 failed only for the PR body's missing `Claim:` line. It was fixed by editing the body and rerunning; no defect.
