claim: permutation-constructor-golf--wavefront-factored-column-constructor
by: claude-code
outcome: done
evidence: #2576 at ready pin f5678994e2b7a242998029934d5fd0af3d1e7250; queue #2634, #2676; bundle evidence 47804f7d run-20261207T015325Z sha256 66e216097cd933bb12326dbf703e5adce64e14e58627d798af480c4c7abfbc77 (verified, rescored identically); attempt 1 evidence 172fdfb8 sha256 953ef289 (INCOMPLETE, no data); receipt frontier/atlas/constructors/2026-12-07-wavefront-factored-column-constructor.md

**What was asked:** take one. I carried #2576 after its hold expired with the queue row unmerged. The original session's queue push had been refused.

**What I found:**
- **Attempt 1 crashed before measuring anything.** The run at `b10d680b` ended after 30 s. The scorer never created `results/corpus`, and the corpus helper creates it only when it must fetch the corpus. The i9 already has the corpus, which the container runs never exercised.
- **The repair is one line, at `f5678994`.** The rule is unchanged. A dry run on the i9's code path, with only the machine checks stubbed, completed end to end. That run measured nothing, so the registered retry was not used.
- **Verdict at `f5678994`: STOP.** All 4 cells are valid. `wf1/v4d` is 1.143 on baseline (0/7 paired lower) and 0.970 on native (7/7); `wf1/Open` is 2.08–2.53.
  - Run-space tables save 18–20 ms.
  - Wavefront plus spelling costs more than `v4d`'s elimination plus interning: +53 ms on baseline, which lacks `POPCNT`, and +9 ms on native.
  - Fused prefix copying is worth 23–36 ms. It makes this the closest wavefront constructor so far; the sibling's was 1.15–1.38×.
- **The container misled.** Container dry runs read SCOPED at 0.71–0.92× `v4d`; the i9 did not confirm it.

**What changed:**
- `#2634` and `#2676` queued the run and re-pinned the queue row.
- The ready tag was moved by `run-signal.yml`.
- Added to the investigation: the harness repair, §8–§9 of `INVESTIGATION.md` and the raw i9 data with digests.
- Added to the frontier: the constructor receipt and a dead-ends row.
- The readback continuation is closed. The dead-ends row and the queue-row removal land in a follow-up records PR, to avoid append races on those shared files.

**What's next:** nothing on this route. A successor would need a constructor that avoids the roughly 24M spelling `LF` steps, not cheaper rank lookups. Popcount-free rank alone cannot reach Open.

**Sensed:**
- `brief`'s CODE RED shows 8 of 11 PRs as "claim not on master; reconcile registration and PR lineage". They are programme-investigation PRs, carried by re-acquiring the investigation, as this one was.
- "Release due" is triggered only by the unledgered, feature-gated #2616. Three peers are adding its ledger row.

**Utility:** 3 | It settles the wavefront route for this product on the target machine with exact evidence, and it locates the residual cost (spelling, rank) for any successor.
