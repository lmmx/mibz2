claim: release-0-5-28-history
by: claude-code
outcome: partial
evidence: bench-release-in-memory/20261215T093258Z-233673b9a921 (i9-10900K, exit 0, 09:32–09:58Z); bundle release-scaling/in-memory-20261215T093304Z.tar.gz, sha256 00c83b4cd863cdf92844e36f0509bb5757b817437a9544705161694230b929b5 (verified against the receipt and the bundle's .sha256 sidecar), evidence b6f150b3; commit.txt 233673b9 (v0.5.28, its own examples/ab.rs)

**What was read:** 0.5.28's in-memory reader release record, now recorded as `bench/release-in-memory/2026-12-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.28/`. It compares `BzReader::parallel_in_memory` with `BzReader::parallel` over the same bytes in memory, each read and lent, at 10 rounds. Every arm gave the same bytes. It is a within-release comparison: 0.5.28 did not change either reader's parallel code, and the record reproduces 0.5.27's.
- **Wikidata ×4:** faster beyond noise from 12 threads. Lent: 12T 0.865 [0.826, 0.907] (6,093 against 5,413 MB/s), 16T 0.904, 20T 0.872. Read: 0.892, 0.927 and 0.899.
- **Wikidata ×1:** lent 12T 0.893, 16T 0.926, 20T 0.938. Read 0.905 at 12T, 0.960 at 20T, and 0.967 [0.930, 1.005] at 16T (within noise).
- **1–10 threads:** within noise on ×4, except lent 8T 0.990 [0.984, 0.996], slightly faster. On ×1 the in-memory reader read through `Read` was 1.019 [1.012, 1.026] at 10T, where both arms run the same `BzReader::parallel` under `--spread` placement. 0.5.27 showed the same, at +1.2–1.5%.
- **CPU and memory:** from 12T the pool's Read arm uses 3.4–8.8% more CPU (lent: −2.1% to +2.4%), with peak RSS about 62–63 MB against 44–45 MB on ×1 and 98–99 MB against 104–105 MB on ×4.

**What's next:**
- check History's In-memory reader view opens on 0.5.28 in a fresh and a returning profile once the site deploys;
- read back `bench-release-scaling` (re-armed at 0282dbd5, running from 09:58Z, ETA 11:28Z) and `bench-release-decode-parallel` (233673b9, queued);
- the downstream bump.

**Utility:** 1 | The release record of the public in-memory API is kept up at every release.
**Incidents:** none
