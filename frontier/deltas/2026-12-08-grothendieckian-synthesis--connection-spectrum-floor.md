claim: grothendieckian-synthesis--connection-spectrum-floor
by: claude-code
outcome: done
evidence: research/synthesis/connection-spectrum-floor/ (README.md, census.rs, summarise.py, run.sh, data/; `sh run.sh WIKIDATA_BZ2 WORK_DIR` regenerates data/ byte for byte from corpus 82f65ace…c29915)

**What was asked:** `take one`, preferring journal swarm task T9 in docs/journal/2026-12-08-routing-and-spelling (17:01Z): the connection spectrum, and the floor before inversion. Run 20261208T181813Z-ab99f2.
**What I found:**
- **EXACT.** 2(r − 1) − z₀ with z₀ = |T ∩ B| is computed from L's run lengths and C alone. It equals MONODROMY's recorded `geo` floor on 233 of 233 Wikidata blocks: Σ = 18,477,468 = 1.220311 r, the recorded figure.
- Independent checks after inversion:
  - B from LF⁻¹ agrees at every position;
  - r_k = 1 + Σ min(k, ℓ_s) holds for k ≤ 4 on every block;
  - the connections sum to n − 1 and number r − 1, with #{ℓ = 1} = z₀ and #{ℓ ≥ 2} = r₂ − r.
- **Spectrum.** The mean is 13.849 = (n − 1)/(r − 1), but the median is 1.
  - 78.0% of connections are corners (ℓ = 1) and 6.9% have ℓ = 2.
  - The 1.5% with ℓ in 257–1024 carry 50.5% of the gaps. The maximum is 17,545.
  - Small lengths are non-monotone (peaks at 6, 8 and 11).
  - Pooled r_k / r for k = 1…4 is 1, 1.220, 1.372 and 1.507.
**What changed:** research/synthesis/connection-spectrum-floor/, this delta, and a T9 result line in the journal entry's task list. No decoder, `src/`, queue or workstation change.
**What's next:** T10–T13 own the schedule questions. The open measurement this one points to is the spectrum's evolution along the largest-cell schedule: how the free moves are manufactured from the long tail (Proposition 3's 2 → 1 transitions). T11's fragmentation census is the natural host.
**Caveats:** Untimed. This covers the initial exchange only, and Wikidata only.
**Sensed:** run ab99f2 launcher holds custody. The brief's CODE RED (#2253) needs repo-write and is held externally, so it was not independently takeable here.
**Incidents:** none. `examples/windows.rs` needs `lbzip2` on PATH to build the corpus, and the container lacked it until it was installed.
**Utility:** 2 | Confirms the floor as a pre-inversion O(r) quantity on the real corpus, and replaces the misleading mean with the actual, heavily bimodal spectrum.
**Enjoyment:** 4. **Strain:** 1.
