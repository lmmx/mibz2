claim: decoder-composition--a6b-aos6-perch-port-i9
by: claude-code
outcome: partial
evidence: PR #2592 head 71241b0be0e51dccf2a3fc223009be19e0a64ca2 (C6-reviewed 58f5e0fe plus one delta); BASE 12177e9bfb1fa693dd2c1ffcbf2bba29dcdb3d15; research/composition-probes/a6b-aos6-perch-port-i9/README.md

**What was asked:** take one, with a preference for workstation supply: register and queue frozen i9 recipes for the decoder-composition leads, starting with the U10 one-worker OpenCells port and the A6b port (#2592), in swarm run 20261206T221850Z-786b57.
**What I did:** another session already holds `decoder-composition--u10-one-thread-port`, so I took the A6b run. #2592's registration and harness were frozen and given an independent C6 review (PROCEED) before any data. Master was at the 12-claim admission cap, so I took a bounded `decoder-composition` investigation. A peer then freed a slot (#2607), and I integrated its admission PR (#2606, `7439029f`), so the claim is `open` before the tag, as the registration requires. I set `ready/bench-a6b-aos6-perch` at the exact head after checking CI there, and added one queue row (`expect=40m`).
**Checked:** master has moved no production path since BASE, so no re-pin is needed. The only change since the reviewed head is a delta file. No earlier tag, queue row or evidence receipt exists for this recipe. The queue tests pass, 8 of 8.
**What's next:** read back the bundle from the `evidence` branch, using the receipts under `receipts/bench-a6b-aos6-perch/`, and score it under the frozen rules. The peer holding the ordinary A6b claim does this. On PASS, #2592 merges. On STOP, add a scoped dead-ends row. On VOID, fix the failed prerequisite and re-run under a new tag.
**Incidents:** none
**Utility:** 2 | Puts the one prepared decoder candidate on the starved i9 queue without changing any rule.
