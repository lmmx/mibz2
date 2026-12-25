claim: release-0-5-37
by: claude-code
outcome: partial
verdict: published
evidence: [Deploy Release run 51736093057](https://github.com/lmmx/mibz2/actions/runs/51736093057), [tag CI run 51736526826](https://github.com/lmmx/mibz2/actions/runs/51736526826), preflight receipt `receipts/bench-release-preflight/20261225T052316Z-d84749b92237` (bundle `release-preflight/20261225T052320Z.tar.gz` at b6d46e3b, SHA-256 627a55447225680cc9dc11cae858bca5f282f0bf6feb32f4fcba86b09631e7da, recomputed), sweep receipt `receipts/bench-recalibrate-0537-r3/20261225T040118Z-24c75b115889` (bundle `recalibrate-0537-r3/run-20261225T040123Z.tar.gz` at 3fee1aac, SHA-256 a2aa6d11ae5e24bbcef8768c48d94c082a18875e47d24218dd7d498eb5306e8e, recomputed)

# 0.5.37 published

Candidate 24c75b11588908ac39a310ca4069f28cc2302273, with #4028 (the Open workers at 2 and 3 threads), #4046 (7 workers at exactly 12 unpinned threads) and #4052 (6 at exactly 10 pinned threads). The release chain signalled one preflight, which came back VALID PASS, then dispatched Deploy Release. It tagged `v0.5.37` and `py-0.5.37` at 72607217. 0.5.37 is on crates.io, on PyPI (five wheels and the sdist, the same set as 0.5.36) and on docs.rs.

- **Section 3.1, checks on the candidate:** green, Miri included.
- **Section 3.2, paired Benchmark:** run 51720749760 on a 4-core AMD EPYC 9V74, no corpus slower beyond noise at 1, 2 or 4 threads. Wikidata at 2 threads −32.9% (−34.5%, −31.3%); `pattern` at 4 threads +3.8% (−2.0%, +10.0%).
- **Section 3.3, feature review:** nothing new; `[features]` is unchanged since v0.5.36.
- **Section 5c, sweep at the candidate:** nothing adopts and no family is VOID, as predicted. At 10 pinned threads 7/28 took 1.0035 [0.9996, 1.0075] of the shipped 6/24 on Wikidata x4 and 1.0494 [1.0151, 1.0850] on text. The predicted text loss was 6% to 10%, so the measured 4.9% is just under it. One finding, not adopted: 4/16 at 6 pinned threads, Wikidata x4 0.9596 [0.9481, 0.9711], slower on text and random.
- **Section 3.5, preflight**, streaming reader against v0.5.36: no primary regression.

| threads | Wikidata | text |
|--:|---|---|
| 1 | 1.0098 [0.9932, 1.0267] | 1.0116 [0.9872, 1.0367] |
| 2 | **0.6149 [0.5982, 0.6321]** | 0.9855 [0.9278, 1.0467] |
| 4 | 0.9878 [0.9626, 1.0136] | 0.9941 [0.9770, 1.0115] |
| 8 | 1.0038 [0.9921, 1.0156] | 0.9938 [0.9650, 1.0235] |
| 10 | **0.9865 [0.9782, 0.9949]** | **0.9694 [0.9511, 0.9881]** |
| 12 | 1.0609 [0.9976, 1.1281] | 0.9699 [0.9381, 1.0028] |
| 16 | 0.9852 [0.9642, 1.0066] | 0.9853 [0.9507, 1.0211] |
| 20 | 1.0243 [0.9889, 1.0608] | 0.9580 [0.9100, 1.0086] |

**Watch Wikidata at 12 threads.** It is the cell #4046 changed. The gate passes because the interval includes 1, but it nearly excludes it, and it does not support a gain there. #4046's evidence is on four copies (0.9805); this is one copy. The release-scaling History run measures it again and is where to look next.

**The flagged CI result on #4028 stands as recorded:** `pattern` at 4 threads 5.1% slower (0.6% to 9.8%), accepted by Louis for #4028 alone. No run was repeated to clear it. The paired Benchmarks required for the three candidates measured +1.6%, +1.0% and +3.8% there, none resolved.

**Release notes.** The generated section did not carry that flag, so the CHANGELOG now does. It also now says that the 12-thread Wikidata gain was measured on four copies and that one copy is unresolved, and gives the 10-thread text gain as the range seen, 3% to 9%.

**Process notes.** Two sweeps in a row adopted a change, and the rule sets no limit on that cycle. The release chain's 15-minute schedule can leave four to eight hours between passes in practice; dispatching `run-signal.yml` with `reconcile` runs the same pass at once.

Open: the four History runs and their readback, the section 6 downstream bump in lmmx/wikidata-pq, the section 6a reader review, and the claim close.

incidents: none
