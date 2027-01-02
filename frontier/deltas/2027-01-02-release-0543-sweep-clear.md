claim: release-0-5-43
by: claude-code
outcome: partial
evidence: origin/evidence 16017cad94e1bd90a646bfb3d52f7cd43fed96f8 recalibrate-0537-r3/run-20270101T223719Z.tar.gz, SHA-256 a6e2680d47cf4860a487da7fb7ca287600034393695d58d62dad3550af5fae61 (recomputed, equal to the receipt and sidecar), attempt bench-recalibrate-0537-r3/20270101T223714Z-0f327077b0f2; Benchmark run 53202251939

# 0.5.43's §5c sweep adopts nothing, and its paired Benchmark shows no loss

`bench-recalibrate-0537-r3` (registration `docs/journal/2027-01-01-recalibration-0543-registration.md`) ran on the i9-10900K from 22:37 to 23:53 UTC on 1 January at 0f327077, whose `src/`, `Cargo.toml` and `Cargo.lock` are the candidate c83763d5's. Exit 0, finished, no VOID, the same input digests as 0.5.42's sweep.

- **Every count in every family keeps its reference.** The shipped worker counts stand.
- **Pinned, 6 threads, 4/16 over 5/20: a finding, not adopted.** Wikidata x4 0.9418 [0.9309, 0.9528], but text 1.0293 [1.0092, 1.0497], slower. Random 0.9981 [0.9944, 1.0018]. Peak memory 0.86, 0.85 and 0.93 of 5/20's.
- **Unpinned, 20 threads, 7/28 over 8/32:** unresolved on Wikidata x4, 0.9720 [0.9290, 1.0171].

**All three predictions held.** As in 0.5.42's sweep, the text loss resolves at 6 pinned threads. That question stays with `pinned6-lazy-4-16-retune`.

**The paired Benchmark** of v0.5.42 against the candidate (run 53202251939, Xeon 8370C, 10 rounds) shows no input slower beyond noise at 1, 2 or 4 threads, and the same bytes throughout. Wikidata at two threads is unresolved, +4.0% [-3.3, +11.9].

**One diagnostic failed, after the timing.** The DRAM counter step did not count, as in 0.5.42's sweep. The recipe says that the verdicts stand, and they do not use it.

**Next:** the section 3.5 preflight, signalled at 0f327077 for c83763d5 against v0.5.42, one attempt, behind `bench-release-0543-inmem`.

incidents: none
