claim: decoder-composition--program-retained-ranks
by: claude-code
outcome: partial
evidence: origin/evidence 645819c3924c77d83b7fec1c337b9d4b3b5f465f (front-ranks-adopt/run-20261225T004239Z.tar.gz, sha256 c395d98d7e4c362421bf5bce50952fe64122189111de6e6ef8c00d0f1dd25ca8) at 21115bc3d4400290bd5f465c7b2c7987d012da1b, exit 0

# The front that writes Open's first pass: Wikidata 4% to 5% faster, 100 kB blocks 20%, ACCEPT

`bench-front-ranks-adopt-i9`, PR #3940, 25 December 2026, 00:42 to 01:12 UTC, i9-10900K, 12 paired rounds. The candidate is `decode_parallel`'s default build at `21115bc3`; the base is the same source without `front-ranks`. By the rule frozen in `adopt/README.md` on that branch the verdict is **ACCEPT**. `score.py`, rerun offline on the bundle, prints the same verdict file byte for byte. The digest and commit match, all 648 rows have `gate.settle_s` 2 and no error, and the machine code is as registered.

Candidate over base, geometric mean of paired wall ratios with 95% interval:

| input | 10 threads | 10 threads, branches aligned | 20 threads |
|---|---|---|---|
| Wikidata x4 | 0.961 [0.949, 0.973] | 0.956 [0.944, 0.968] | 0.960 [0.952, 0.969] |
| Wikidata x8 | 0.955 [0.947, 0.964] | 0.952 [0.941, 0.964] | |
| 3,532 distinct blocks | 0.953 [0.948, 0.959] | 0.942 [0.935, 0.949] | 0.944 [0.935, 0.953] |
| Wikidata x1 | 0.954 [0.937, 0.971] | 0.974 [0.956, 0.992] | |
| x1 in 100 kB blocks | 0.802 [0.784, 0.821] | 0.805 [0.792, 0.819] | |
| x1 in 200 kB blocks | 0.824 [0.807, 0.842] | 0.836 [0.813, 0.860] | |
| x1 in 400 kB blocks | 0.963 [0.942, 0.985] | 0.963 [0.943, 0.984] | |
| `text` | 0.997 [0.966, 1.028] | 0.982 [0.934, 1.032] | 1.038 [0.998, 1.080] |
| `runs` | 1.007 [0.980, 1.035] | 1.004 [0.986, 1.022] | |
| `pattern` | 1.006 [0.987, 1.024] | 0.997 [0.982, 1.012] | |
| `records` | 1.003 [0.980, 1.026] | 1.026 [1.005, 1.049] | |
| `random` | 1.022 [0.996, 1.048] | 1.015 [0.975, 1.058] | |

The distinct blocks go from 1,084 to 1,036 ms at 10 threads. They were 0.987 in the first run (#3958), when output over 1 GiB was decoded twice; #3628 ended that.

**Predictions.** Every Wikidata cell at 10 threads in the default layout fell in its predicted range, and x4 and distinct at 20 threads are within 0.01 of 10. Three missed: `text` at 20 threads is 0.04 from its 10-thread ratio, not 0.01. Guards were to stay within 1%, and `random` is at 1.022 as built and 1.015 aligned, `records` at 1.026 aligned. Peak memory was to stay within 2%, and it rises 3.5% to 3.8% on 100 and 200 kB blocks and 2.3% to 2.5% on 400 kB blocks; elsewhere at most 1.2%.

**What stays open.** `text` at 20 threads and `random` at 10 are not resolved. Their intervals include 1, but reach 1.080 and 1.048, so this run does not show them level. `records` in the aligned layout is a loss beyond noise. By the frozen rule it does not decide, because the front takes none of its blocks. It is recorded here, not explained.

**ACCEPT is not yet a merge.** CI's bench has `random` at +6.5% [4.2, 8.9] at 2 threads at this head on an EPYC 9V45, and at +6.9% and +7.4% at 1 and 2 threads at the head before it. PERFORMANCE-POLICY section 2 rule 3 does not accept that. The permitted repeat, on an EPYC 9V74, showed no loss, and two placement tests never drew a 9V45, so the cause is unknown. This run is on another CPU at 10 threads and does not settle it.

**What's next.** One new head of #3940: master merged (with #4028, which changes the streaming decoder that CI times at 2 threads), these figures in the changelog, then the full checks, CI's bench and an independent review at that head. If `random` still loses there, repair it or bring the exact trade-off to the owner. The earlier losses are reported with it whichever way it reads.

**For the queue tools.** `queue_rows.py` grants a row to an investigation registered by a run card, but `run_requests.py` refuses to signal that row, because it wants `bench/cooperative/<recipe>.json`. The row needed `--before-signal` and a manual `run-signal.yml` dispatch (51695054165). Naming the run card in `claim=` may avoid it; that is untested.

incidents: none
