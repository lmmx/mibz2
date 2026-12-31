claim: frame-pool-i9-queue
by: claude-code
outcome: done
evidence: `evidence` branch, frame-pool-i9/run-20261227T192942Z.tar.gz (sha256 6c279b34109baf27422dc9a3bb369449cabfadba1ab838fc4f0a18b52b69486a); attempt bench-frame-pool-i9/20261227T192712Z-58b4ce5b0990; PR #4139 at 58b4ce5b; review 6521639938

# Shared 2 KiB frames: 7.5% faster on Wikidata x4, but two small guards lose. The rule returns #3987, 2.2% faster

`bench-frame-pool-i9` ran once at the reviewed head, 19:27 to 19:39 UTC. The digest matches, all 2,412 decodes are present with the registered output, and the frozen scorer rerun offline gives the same file. A second scorer, written from the registration's text, agrees. Verdict **`LAZY_PAGES`**. Nothing is adopted, and there is no second run.

`decode_parallel`, fresh output, ten unrestricted threads, against master b1ae85b5 (the decoder source of 0.5.39), default and `jcc32` builds together:

| input | rounds | #3987's lazy pages | shared pools and 2 KiB frames |
|---|--:|---|---|
| Wikidata x4 | 129 | **0.978 [0.975, 0.981], -2.75 ms** | **0.925 [0.922, 0.928], -9.43 ms** |
| Wikidata x1 | 48 | **0.962 [0.954, 0.971]** | **0.905 [0.899, 0.911]** |
| distinct Wikidata (`h06`) | 48 | **0.973 [0.967, 0.979]** | **0.867 [0.860, 0.874]** |
| `text` | 24 | 1.005 [0.994, 1.016] | 1.000 [0.986, 1.015] |
| `random` | 24 | 0.996 [0.988, 1.005] | 0.994 [0.981, 1.007] |
| `records` | 24 | 1.007 [0.998, 1.015] | **1.0154 [1.003, 1.028]**, +0.23 ms |
| `runs` | 24 | 1.001 [0.972, 1.030] | 1.025 [0.995, 1.055] |
| `pattern` | 24 | 1.001 [0.980, 1.023] | 1.001 [0.983, 1.020] |
| `onebyte` | 24 | 1.007 [0.981, 1.033] | **1.029 [1.003, 1.055]**, +0.09 ms |

Median x4 times: master 124.57 ms, lazy pages 121.94, frames 115.53. Peak memory on x4 is 2% lower in both; no file passes the limit.

**The gate opened.** Over 12 rounds of x4 the frames read 258 MB less [226, 290], wrote 363 MB less and took 5,106 fewer faults. The lazy pages read **73 MB more** [60, 85], wrote 98 MB less and took 4,699 fewer faults.

**Why the frames did not pass.** A small file loses if it is slower beyond noise and by more than 1.5%. `records` is over by 0.04 of a point and `onebyte` by 1.4. A neutral arm would lose two guards in about 1% of runs, so chance alone is unlikely. A fixed cost of about 0.07 ms a call [0.02, 0.12] fits all six small files, but that was fitted afterwards. Counted on a VM, the frames are never used on five of the six; what those files pay for is a slab nobody touches and code laid out differently. Counts price that at 0.01 to 0.03 ms, so part of the loss is unexplained.

**Is the x4 gain real?** 128 of 129 rounds, both builds, every place in the order, both halves of the run; user and kernel time fall by 87 core-ms, which is the wall gain over ten workers. `text` and `random` do not move. Not recorded: clock speed, and whether it repeats on another day.

**Forecasts.** Reads and faults landed inside their ranges for both arms. Times did not: frames -1.4 ms (-3.2 to +0.3), lazy pages -1.0 (-2.2 to +0.5), x1 frames -1.2 (-2.5 to +0.2), measured -3.42. The price of a line of memory was too low, and writes were left out. With every price at its most favourable the campaign's list gives 5.2 and 2.2 ms. The run cannot say which part was missed, nor split the shared buffers from the 2 KiB pieces.

**#4104's stop stands, but one rule drawn from it does not.** Both arms drop a larger fill than A2 did and both are faster, so dropping the fill is not by itself a loss. The lazy pages read more, as A2 did, and still gain. Why A2 lost time is open again. The lazy pages do not meet that row's condition for reopening (fewer reads at the controller). The frames do.

**What's next: Louis's choice.** The two savings overlap and must not be added, nor added to #4113's `life`. (1) *The frames, by a separate trade-off decision* (PERFORMANCE-POLICY §2a), recommended: 9.4 ms on x4 against 0.23 and 0.09 ms on two synthetic files. That still needs a production PR, a B5 review for adoption, the items left in #4139's REVIEWS.md and green CI. (2) *#3987, as the rule says:* un-park it with the free-list repair the measured code carries. Safe Rust, 2.7 ms. (3) *A repaired pool,* its slab made only when a block first needs it: new code, so a new registration.

**Queue lock.** This claim's holding checkout was deleted before its lock was released. Louis had it released at 21:07 UTC. The queue row is retired separately, when `stream-shared-i9-queue` lets go of the file.

incidents: a hold stranded by removing the worktree that took it, as above
