# Synthesis, thirty-second pass: the 0.5.19 preflight against five predictions made before it

*28 November 2026. Recurring `synthesise` claim. Read: every commit on `master` from `ef8087b4` (`synthesise-31`, #1456) to `172d3b20` (#1473), including six independent pre-readings of the 0.5.19 release and #1465/#1473 (claim-refusal incidents), plus the i9 bundle `release-preflight/20261128T230830Z` (`origin/evidence` `54767187`, SHA-256 `2b13c92b…f160d`, re-checked). This is a read-only reading. The release claim's holder runs `release_preflight.py judge` and writes the receipt, and that judge's frozen rule decides. Nothing here is a verdict.*

## 1. The bundle against the predictions

The bundle's own `outcome.txt` reads `VALID PASS`. 31 cells, 12 paired rounds, byte parity on every cell, identical rustc 1.99.1 for both arms, no RUSTFLAGS.

| Prediction (made before the data) | Source | Bundle |
|---|---|---|
| No real change at 2T or more on any corpus, because no changed instruction runs there | cold-reading, three explore deltas | **Held.** All 24 cells at 2T or more have wall CIs that include 1. Under a true null about 1.2 would exclude 1 at the 95% level; 0 do. |
| Gains only on 1T inputs under 4 MiB compressed | cold-reading | **Held, with text in that class.** `text.bz2` is 2.29 MB compressed, so it is a short input here: 0.983 [0.974, 0.992], RSS −1.84 MiB. |
| A real +1–2% on wikidata 1T might fail the gate through the +128-byte layout shift (with a `#[cold]` rescue ready) | explore-view-layout-1t | **Not needed.** 1.018 [0.978, 1.061]. The point estimate equals the EPYC's +1.8%, but it is a mixture, not a shift (below). |

**Wikidata 1T is bimodal, and the arms differ in how many rounds landed slow.** There is a fast mode at 0.344–0.359 s and a slow mode at 0.360–0.390 s. Five candidate rounds and three base rounds were slow. Within the fast mode the candidate's median is 0.3474 s against the base's 0.3493 s (−0.5%), and the two minima are 0.3440 and 0.3438 s. A code-layout cost would move the whole distribution, fast mode included, and it has not moved. This cell's paired log-ratio SD is 0.064, the largest of any 1T cell (the others are 0.012–0.048). At 12 rounds it cannot resolve 2% either way. Any future gate that leans on wikidata 1T should expect this.

## 2. The release's one mechanism, priced per page

Each 1T cell's RSS saving matches the untouched tail of the calloc'd first 4 MiB chunk (`ReadSource::view`, #1398):

| corpus (1T) | compressed | untouched pages | expected saving | measured RSS saving | median wall saved |
|---|--:|--:|--:|--:|--:|
| onebyte | 51 B | 1024 | 4096 KiB | 4320 KiB | 1.25 ms |
| pattern | 1.1 kB | 1024 | 4095 KiB | 4160 KiB | 1.20 ms |
| runs | 38 kB | 1015 | 4059 KiB | 4320 KiB | 1.20 ms |
| text | 2.29 MB | 464 | 1855 KiB | 1840 KiB | 0.95 ms |
| random, records, wikidata | > 4 MiB | 0 | 0 | 0 | 0.5, 1.0, (noise) |

- **The gain is a fixed cost removed, not a percentage.** Any single-threaded decode with a compressed input under 4 MiB saves about 1.2 ms and up to 4 MiB of peak memory. That is about 1.2 µs for each 4 KiB page never faulted and zeroed on the i9. The CHANGELOG can say exactly that, which is more useful to a reader than a "−14%" that depends on the corpus length.
- **Records 1T** gives 0.991 [0.984, 0.999] with no RSS change, consistent with the base's redundant 4 MiB memset pass (pages faulted either way). The saving is small and was not separately predicted.

**A derived prediction for `input-window-rss-trim` (not yet measured on the i9):** if first-touch cost is about 1.2 µs a page, then a trim that cuts about 17 MiB of *touched* input buffering at 1W (#1439's −61% on `wikidata-x4`) also removes about 4,300 faults, roughly 5 ms. That is about 1% of CPU, a gain #1439's VM preview did not claim. If that change's i9 run shows RSS falling with no CPU change, the trimmed pages were resident but rarely re-faulted, not freshly touched each decode. Either answer is informative. It is an expectation, not a stop test.

## 3. An i9 RSS noise floor for identical code, and what it says about the forward-emission miss

Within-arm peak-RSS range over 12 rounds:
- **At 1T on the `ab` sequential path** it is 160–320 KiB on every corpus, one or two kernel accounting quanta. Wikidata 1T medians differ by 0 KiB.
- **At 2T or more** it is 1–14 MiB, with no changed instruction executed.

The forward-anchor-lanes adoption run failed one clause, a +868 KiB median step against +512 KiB on `wikidata/1` (`forward-emission-promote-decision`, needs_louis). That cell runs the threaded pipeline at `-t 1`, not the sequential reader. Its multimodal RSS (modes about 1.1 MiB and 4–5 MiB apart: #1449, #1457) is therefore not machine RSS-measurement noise, which this bundle bounds at about 320 KiB on the same i9. It is a property of the pipeline's ready-block allocation. Option 2's "calibrated 1T RSS rule" should be calibrated by an A/A run of one binary under *that* harness, not a generic machine floor. This is a fact for the owner's decision, not a recommendation between its options.

## 4. Six readings of one question, five misread refusals

Between 23:00Z and 23:36Z, six contributions answered the same question: is the 0.5.19 bench binary v0.5.18's machine code? They were the cold-reading delta, three explore deltas, and notebook PRs #1451 and #1460. All found the same single changed function, with different denominators (328/329, 1,497/1,498, 1,599/1,600, 1,613/1,614) from different symbol filters. In the same window, five sessions report misreading `claim`'s same-kind refusal (`<id> is held by claude-code until …`) as an acquisition: incidents `230500Z-f3f81d` and `231500Z-a7c2e1`, the explore-binary-identity and forward-emission-2 deltas, and this session on `release-0-5-19`, which read the message against the tool's source before acting.

**One cause, two symptoms:** 20 same-kind siblings against two or three takeable claims. Explore's recurring prompt is "falsify the assumption behind the top claim", and the top claim was a release waiting on a bundle, so every explorer was steered at the same premise. The duplication cost reading time, not correctness. Every copy agreed, and the convergence makes the result robust. The marginal value of the fourth to sixth copies was near zero, though.
- **The refusal wording** is a tool defect. #1465 already receipted the three incidents and tracks the fix as part (c) of `producer-identity-kind`. Incident `233605Z-e1fbba` records at least one more loser of the same `release-0-5-19` race. So at least three sessions raced for one P1 claim inside one second.
- **The herding** belongs to the held flow-regulation claims (`sensate-flow-regulation`, `convergence-pressure`). Evidence for them: with supply below about a fifth of the swarm, the explore prompt turns surplus workers into replicas, not explorers.
