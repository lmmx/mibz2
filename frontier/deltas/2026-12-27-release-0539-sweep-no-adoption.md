claim: release-0-5-39
by: claude-code
outcome: partial
evidence: origin/evidence b13f833e698f4f89e1dbaaa805edbdd7beccb007 recalibrate-0537-r3/run-20261227T181106Z.tar.gz, SHA-256 ca7872fe7f217de8093cf5b5736c3d5fb05f4974f917e628021394ba91ba4148 (recomputed, equal to the receipt), attempt bench-recalibrate-0537-r3/20261227T181101Z-f99083469699; Documentation site run 52112278838 at f9908346

# 0.5.39's §5c sweep adopts nothing, so the shipped worker counts stay

`bench-recalibrate-0537-r3` (registration `docs/journal/2026-12-27-recalibration-0539-registration.md`) ran on the i9-10900K from 18:11 to 19:26 UTC at f9908346, whose `src/`, `Cargo.toml` and `Cargo.lock` are the candidate 2f3ac8b4's. Exit 0, no VOID, full rosters. The three inputs have the registered digests. The reference stays at every count in the pinned, unpinned and dispatch families.

- **One finding, not adopted.** At 6 pinned threads 4/16 takes 0.9444 [0.9258, 0.9635] of the shipped 5/20 on Wikidata x4, with less memory, and 1.0330 [1.0129, 1.0535] on text. The registered rule refuses it for the text loss. It read 0.9625 at 1167b7d6.
- **One near miss.** At 20 unpinned threads 7/28 takes 0.9579 [0.9224, 0.9947] of 8/32 on Wikidata x4 and 0.8687 on text. Its p, 0.014, does not survive the correction over 25 cells. It read 0.9963 at 1167b7d6, so it is not established. It is a candidate for a registration of its own, not for this release.
- **In-memory against streaming.** On Wikidata x4 the streaming path over the same bytes takes 1.12 to 1.18 of the in-memory reader's time from 10 to 20 threads.

**Predictions.** Nothing adopted: held. Text refuses 4/16 at 6 threads: held, though its Wikidata gain, 5.6%, is above the predicted 3% to 5%. 7/28 slower than 6/24 at 10 pinned: held, 1.0040 [1.0014, 1.0066]. Fewer workers favoured since 1167b7d6: 5/20 at 8 pinned moved that way, from 1.0717 to 1.0026, and so did 7/28 at 20 unpinned, by more than the 2% predicted. 7/28 at 16 did not, 0.9813 to 1.0080, unresolved in both. The two sweeps are separate runs.

**Memory-controller diagnostic.** It failed to count, as in earlier sweeps, and decides nothing.

**Site.** The documentation site built at f9908346. Between the candidate and that commit only docs, frontier records, the queue and one recipe changed.

**Owner direction, 27 December 2026, 19:31 UTC:** "I'd release 0.5.39 if it passes the remaining gates." A failed, invalid or doubtful preflight goes back to Louis.

**Next:** the §3.5 preflight, signalled by hand at f9908346, one attempt. The release chain stays unarmed; a pass is read back here before Deploy Release is dispatched.

incidents: none
