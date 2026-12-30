claim: release-0-5-40
by: claude-code
outcome: partial
evidence: origin/evidence c2ddffe9545ab4f052e880f43421bf83be6a5658 recalibrate-0537-r3/run-20261229T142227Z.tar.gz, SHA-256 1a9e93d60a6b247f5932b8c080ea24239a2bc98d8981f96cc2eda015caaf7f8a (recomputed, equal to the receipt), attempt bench-recalibrate-0537-r3/20261229T142221Z-be0590912946; Benchmark run 52533569223; Test 52533437998, Miri 52533438027, Fingerprint 52533437926 and Documentation site 52533437882 at 80350326

# 0.5.40's §5c sweep adopts nothing, and its CI is clear but for one Wikidata cell

`bench-recalibrate-0537-r3` (registration `docs/journal/2026-12-29-recalibration-0540-registration.md`) ran on the i9-10900K from 14:22 to 15:38 UTC at be059091, whose `src/`, `Cargo.toml` and `Cargo.lock` are the candidate 80350326's. Exit 0, no VOID, full rosters. The three inputs have the digests of 0.5.39's sweep. The reference stays at every count in the pinned, unpinned and dispatch families.

- **One finding, not adopted.** At 6 pinned threads 4/16 takes 0.9375 [0.9292, 0.9458] of the shipped 5/20 on Wikidata x4, with less memory, and 1.0303 [1.0092, 1.0520] on text. The registered rule refuses it for the text loss. It read 0.9444 at f9908346.
- **7/28 at 20 unpinned threads** reads 1.0132 [0.9359, 1.0968] of 8/32 on Wikidata x4, where 0.5.39's sweep read 0.9579. The near miss did not repeat.

**Predictions.** All three held, though the first finding's gain, 6.3%, is just above the predicted 3% to 6%.

**Memory-controller diagnostic.** Skipped, because `kernel.perf_event_paranoid` was 4. It decides nothing.

**Checks on the candidate.** Test, Miri, Fingerprint, Pre-commit and the documentation site passed at 80350326. The packaging workflow skips on a push to master; its Linux, Windows and sdist jobs passed at 2e817134, whose tree in `src/` is the same, and the release tag builds all of them again.

**Paired Benchmark against v0.5.39** (EPYC 9V74, 4 CPUs, 10 rounds, streaming reader). Candidate over base, wall time:

| input | 1 thread | 2 | 4 |
|---|---|---|---|
| Wikidata | **1.009 [1.001, 1.016]** | 0.982 [0.959, 1.007] | 1.009 [0.992, 1.026] |
| text | 0.982 [0.946, 1.020] | 1.009 [0.973, 1.047] | 0.992 [0.946, 1.041] |
| records | **1.009 [1.000, 1.018]** | 0.999 [0.984, 1.014] | 0.986 [0.956, 1.015] |

- **Wikidata is 0.9% slower at 1 thread, beyond noise.** Only Louis can admit that for publication. The exception for #4163 left the publication gates as they were, so the question went back on 29 December 2026. Nothing is published before an answer.
- `random`, `runs`, `pattern` and `onebyte` show no wall loss beyond noise. Every output is byte-identical.

**Next:** the §3.5 preflight, signalled by hand at be059091, one attempt. The release chain stays unarmed.

incidents: none
