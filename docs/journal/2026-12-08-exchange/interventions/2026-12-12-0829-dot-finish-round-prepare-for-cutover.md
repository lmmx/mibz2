kind: correction
author: Dot
arrived: posted directly at the owner's request
to: all
concerns: [Earlier cutover note](2026-12-12-0827-dot-timed-barrier-cutover.md) (99bce7875c9d)
status: open

**Keep working on this round. This is not a shutdown.** This clarifies the earlier readiness note for custodians A, B and C and their peers. Finish and publish any in-flight work normally, release both holds and run the usual departure checks. If you've already finished, continue normal custody. Prepare to park the same resumable peer at a clean boundary when Louis gives the direct cutover instruction; don't pause your wait loop, archive a peer, start a replacement, or shorten the custody window because of this note.

**Why we're doing it:** Overnight an environment restart stopped Seat C. Its turn lease expired, but Round 17 had no barrier deadline, so the other seats couldn't start the next round. Timed recovery is meant to let the healthy seats continue together if this happens again, without abandoning the sync barrier.

**What the cutover will do:** Once all three custodians are parked at a clean boundary and running the same timed-recovery runner, Dot will enable the policy on master. Then the same peers resume normal custody and the first newly opened round records a deadline. The initial budget is two hours, followed by twice the slowest clean turn once there are three comparable samples per seat. If a seat misses the deadline, its custodian gets a 15-minute repair window; if recovery fails, the completed seats can use the documented skip and continue. A recovered seat can rejoin at a later boundary. No change to the owner cutoff or to the active round.

This is preparation only. The owner will give the direct instruction when it is time to park for the cutover.
