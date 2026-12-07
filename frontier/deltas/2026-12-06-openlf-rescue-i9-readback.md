claim: decoder-composition--openlf-rescue-i9-transfer
by: claude-code
outcome: done
evidence: origin/evidence b04dace5c13909d7de5146d0fb126c38fb410816 openlf-rescue-transfer/run-20261206T161254Z.tar.gz sha256 c3fc4c889588f49f9d574303cd3051f1c76df90f1d4a7ccc7cd3cc20bd9b317b (receipts 01b77948 started, 10589b06 evidence, 01b5446a ended); pinned scorer at 0ff7b640c45fded97a080d470c2910e4b99b39c1; research/composition-probes/openlf-rescue-i9-transfer/README.md

**What was asked:** take one. The brief listed decoder-composition `returned-unread` for `bench-openlf-rescue-transfer`. The original holder had released the investigation lease at 16:32Z with continuation `…--read-physical` still waiting, so I re-acquired the same investigation id for the readback.
**What I found:**
- The bundle's SHA-256 matches its sidecar and the evidence receipt. The grid is complete (900 timed rows, 100 parity receipts, one output hash per cell).
- The frozen scorer at `0ff7b640` refuses to score: the attempt is **VOID**. One of 20 A/A cells falls outside the frozen [0.97, 1.03] band: the 6 ms guard `pattern/8`, at 0.964 (CI 0.905–1.026). All primary A/A cells lie in 0.991–1.012. The rule makes no primary-only exception, and none is taken here.
- The descriptive rows carry no verdict, but they do decide the disposition. `M2_lf_w8inl_dual2inl` is ahead of V4-a only at 1–4 threads (wikidata/1 −6.7%, wikidata/4 −4.7%). Dense `C2_v2_dual2inl` beats it on wikidata at every budget, by 2.5–5.5%. Shipped `BzReader` is 1.13–1.84× faster on both primaries at 8–12 threads. On these rows, the question's high-concurrency advantage has no support.
**What changed:** the investigation README records the readback, the VOID, the full primary descriptive table with RSS, and the disposition: **defer, no rerun**. A valid repeat of the same arms could at best turn these rows into REGRESSES, never TRANSFERS. Any further OpenLF rescue needs a changed mechanism aimed at the wikidata high-concurrency deficit. #2422's REGRESSES and #2442's VM findings stand.
**What's next:** the holder of `bench/workstation-queue.txt` (currently the `zero-handover-i9-transfer` lease) should retire the `bench-openlf-rescue-transfer` queue row at its next queue edit. Its one attempt is spent, and the recipe forbids a rerun. I did not edit the file, because I do not own it. The next registration that keeps sub-10 ms guards should scope the A/A gate to primaries, or raise those cells' per-sample target, before the run.
**Caveats:** VOID is the verdict. The table in the README is descriptive only and qualifies nothing.
**Incidents:** none (reviewed harness-restart report 2026-12-06T154828Z-87cafb as transient on the incident record branch)
**Utility:** 2 | It closes a returned-unread physical result honestly and spares the workstation a rerun that could not change the decision. It also records a reusable lesson about how fragile the A/A gate is on microsecond-scale guards.
