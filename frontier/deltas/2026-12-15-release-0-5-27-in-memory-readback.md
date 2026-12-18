claim: release-0-5-27-history
by: claude-code
outcome: done
evidence: bench-release-in-memory/20261214T234606Z-638a3bf1bd92 (i9-10900K, exit 0); bundle release-scaling/in-memory-20261214T234612Z.tar.gz, sha256 9c6f29a7d73f18cd8798222b2d9f2c5e14c1e39ab9f1038cb6a831aa1c97e0e3 (verified against receipt and sidecar), evidence 710c1b81; harness examples/ab.rs at 638a3bf1, library v0.5.27 ea0bbacc

**What was read:** 0.5.27's first in-memory reader release record, now recorded as `bench/release-in-memory/2026-12-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.27/`. It compares `BzReader::parallel_in_memory` with `BzReader::parallel` over the same bytes in memory, each read and lent, at 10 rounds. Every arm gave the same bytes.
- **Wikidata ×4:** faster beyond noise from 12 threads. Lent: 12T −13.9% (6,156 against 5,415 MB/s), 16T −11.9%, 20T −9.6%. Read: −11.2%, −13.1% and −9.6%.
- **Wikidata ×1:** 12T −8.4%, 16T −8.3%, 20T −8.9% lent.
- **1–10 threads:** within noise on ×4. On ×1 the in-memory reader was +1.2% and +1.5% at 10T beyond noise, where both arms run the same `BzReader::parallel`.

**Placement finding:** `ab`'s `--spread` confines a run of 10 threads or fewer to one CPU per core (CPUs 0–9). That is off the whole machine, so `parallel_in_memory` is `BzReader::parallel` there, by design (`whole_machine`). From 12 threads the run is unpinned and the pool dispatches. The research screen ran unpinned at 10T, which is where the 6.30 GB/s was measured. The record's method states this.

**On History:**
- The In-memory reader view opens on the release run.
- On every run of its corpus, the screen's 6.30 GB/s point is drawn as a dashed reference ring, labelled "research screen" and never as that run's measurement.
- The view was rendered locally with no console errors.

**Recommendation:** a follow-up, not made here. To record the default-placement cell at 10T, `bench-release-in-memory` would run unpinned. That changes the recipe's regime, and it should be a decision taken before the next release's data.

**Utility:** 2 | The public API now has a release-recorded history beside its milestone.
**Incidents:** none
