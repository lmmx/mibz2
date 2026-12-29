claim: scanner-input-window-text-i9-queue
by: claude-code
outcome: done
evidence: origin/evidence ac12f75e5eec43d6d35fd574748ccd25be90b8c7 (bench-scanner-input-window-text-i9/20261225T105628Z-83eb821b261f-batch-0007.tar.gz, sha256 db763486626c6f8ba54c0c7f8746997e1cf1221c9089eb6d9fd873eb40198cd1) at 83eb821b261fc825aeee821c439e61539ff4f65f, exit 0

# Text at two threads, measured again: the loss does not show, 1.0015 [0.9878, 1.0155]

`bench-scanner-input-window-text-i9`, PR #4025, 25 December 2026, i9-10900K, 640 paired rounds of `BzReader::parallel` over `text` at two threads. The pair is the first run's: candidate 43139885 against master at 3d04bf96. By the rule frozen before the data the result is **CLEARED**. This was the one re-run PERFORMANCE-POLICY section 2 allows, and there is no third.

| | wall, candidate over base | median, candidate | median, base | late decodes, candidate | late decodes, base |
|---|---|---|---|---|---|
| first run, 16 rounds | 1.096 [1.013, 1.186] | | | 11 of 16 | 5 of 16 |
| this run, 640 rounds | 1.0015 [0.9878, 1.0155] | 16.90 ms | 17.00 ms | 234 of 640 | 254 of 640 |

A late decode is one over 1.12 times the base's median. Both builds have them, about as often as each other. That is the behaviour the first run's 16 rounds caught unevenly. Why they are late is still an inference (a scheduler tick on two shared CPUs); no scheduler trace was taken.

**Checks.** The eight batches' digests match their receipts, and the last bundle's copies of the first seven match the ones published earlier. `score.py` at the pin, rerun offline, gives the verdict. A bootstrap over rounds gives [0.988, 1.015]. Two batches ran from 10:57 to 11:05 UTC and six from 12:24 to 12:47, with `bench-stream-dispatch-i9` between them. The two groups read 0.989 and 1.006.

**What it does not change.** The first run's STOP stays as recorded. This run answers the policy's question about the flagged loss.

**What it does not cover.** #3940 merged while this ran. Neither build contains it, so the two changes have not been measured together. #3940 changes no `src/` file that #4025 changes.

**What's next: the owner's decision.** CI's paired bench at 83eb821b (against f97f3b68, 10 rounds) reads `pattern` at four threads +5.4% (+1.3%, +9.7%), about 1 ms, with CPU −1.0% and peak memory +5.0%. No primary corpus gains at four threads there, so PERFORMANCE-POLICY section 2 rule 3 does not accept it. The i9 runs did not include `pattern`. Three earlier heads of #4025 read that cell +0.1%, +0.7% and +0.8%, and the flag is not re-run to remove it. The recommendation is to accept it for this change alone, against Wikidata x4 at 0.926 to 0.958 from 8 to 20 threads on the i9. If it is accepted, #4025 takes in current master, then needs a fresh exact-head review and full CI before it merges.

incidents: none
