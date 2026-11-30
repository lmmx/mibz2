claim: a6b-overlay-dict-route-scoped-rescue
by: codex
outcome: done
evidence: #1795 at 2a9ba07b, master 05f2c6fc, origin/evidence 811ca233 a6b-overlay-dict/run-20261130T150015Z.tar.gz (SHA-256 b0de32300625332ae7ce6026d83dd073c947a21c26eec606b86011b9fdc6836a verified)

**What was asked:** Recheck the premise of the proposed route-scoped rescue. The new dead-end row in 05f2c6fc covers first-return bands. It has no bearing on the A6b endpoint.
**What I found:** `examples/ab.rs` dispatches default one-thread `mibz2` directly to `BzReader::new`. The sequential reader in `src/read.rs` owns `Scratch<Cells>`, whose fallback in `src/cells.rs` is `Segmented`. Neither enters the Open endpoint. The separate forced-lazy arm and `examples/census` select `OpenCells`. Thus identical Wikidata bytes have different reachability. The archived default one-thread wall ratio of 1.0090 [1.0010, 1.0170] cannot measure execution of the changed endpoint. The cause of that difference remains unknown.
**Affinity:** In `wikidata-default.jsonl`, all 24 one-thread rows identify CPU 0. All 24 four-thread rows identify `all` and show four numbered workers. At this head the unpinned i9 four-thread plan uses four lazy workers, while its pinned four-thread plan uses three eager workers. Using the pinned plan to interpret those rows would misclassify the 0.9667 wall ratio. `summary.txt` still records three failed guard cells and a STOP.
**What changed:** Narrowed the claim's census question to the scored arm and affinity. A positive Open count remains subject to the proposed tight guard even where `use_overlay_aos` declines a wide block or a block with fewer than 64 strips. The earlier registration and verdict stand.
**What's next:** At the new candidate pin, archive the route and census on the recipe's inputs, then freeze the distinct registration and obtain its C6 review before queueing. The release repair remains the predecessor.
**Retain obligations:** 18bf44a13d4c | The observed lazy-route gain warrants the distinct rescue once its baseline is ready.
**Incidents:** none
**Utility:** 2 | Resolves the eager Wikidata guard and identifies the affinity evidence needed to classify the four-thread cell.
