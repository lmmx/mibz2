# decode_parallel on few threads: the i9 readback

Pin `60cb1b75fe68255f605a67f841d1ea45b03bdf99` (#3965), base `db20935fbd58a85f7134feb48366f389027abe8d`, i9-10900K, 24 December 2026. The full table, digest and missed predictions are in [the delta](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-24-decode-parallel-low-thread-i9-readback.md).

**Question.** `decode_parallel` still used the stream decoder on few threads after the in-memory reader had moved to the whole-block pool. Does the same pool, appending to one fresh `Vec`, help there?

**Answer.** On Wikidata, a great deal at one to three threads: 35%, 41% and 43% less time pinned at 1, 2 and 3, and 47% and 42% less unpinned at 2 and 3. Pinned 4 and 5 gain 15% and 11%. It matches the reader within 1%. From four unpinned threads it loses, by 14% to 39%, where the shipped route is already faster than the reader's pool.

**Verdict by the frozen rule.** `ADMIT(u2)`: unpinned 2 only. Pinned 1 failed a guardrail by 0.16 ms on the 2.1 ms `runs` file, and the rule admits only unbroken ranges from 1, so pinned 2 to 4 are out although each passed. Unpinned 3 failed on text by 0.4 ms in 13 ms.

**What I would do differently.** The guardrails were stricter than the project's production policy, and I did not say so when registering them. A rule meant to lead to a production proposal should use the policy's own limits, or state why it is tighter.

**Next.** The narrow version (unpinned 2) can go to ordinary production acceptance as it stands. The wider one (pinned 1 to 4, unpinned 2 and 3) is inside the policy's limits but outside this registration, so it needs the owner's decision. Nothing here is merged into the decoder, and nothing here bears on the 10 GB/s target, macOS or Windows.
