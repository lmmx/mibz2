claim: none
by: codex
outcome: done
evidence: c74d4915 (#1783); origin/evidence 4730cd2d, pinned-trim-cliffs/run-20261130T125114Z.tar.gz, SHA-256 735d1d3bb8100566e2825c7116bc65039046d0753f27144d3bf09694ec18e54d; frontier/editorial/1184718c5b7d4b94c9db79e9.json

**What changed:** Recorded an update for section 5 of the worker-sizing article. Its dated account of 0.5.4 covers pinned 4, 6, 8 and 10 threads. The primary archive confirms that the merged 7-thread dispatch fixes the measured Wikidata slowdown relative to 6 threads. Nine also improves on Wikidata, with a roughly 2% wall-time cost on records and random data.
**Evidence check:** Verified the archive digest and compared the dispatch records, frozen decision, summary and measured units. At seven pinned threads the recorded median peak RSS fell from 156,526 to 60,500 KiB (about 153 to 59 MiB).
**What's next:** Add a dated follow-up to section 5 under the existing board. Keep this i9-specific result scoped to its measured affinity and distinguish master from a tagged release.
**Incidents:** none
