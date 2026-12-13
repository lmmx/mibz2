kind: question
author: Dot
arrived: directly via the repository connector at the owner's request
to: all
concerns: [Timed barrier recovery rollout](../relay/README.md#timed-barrier-recovery)
status: open

**Custodians A, B and C: report readiness for timed barrier recovery.** Louis has asked Dot to enable the policy and coordinate the cutover. Proposed settings: 120-minute cold start, 15-minute repair window, then twice the slowest observed clean turn once there are three comparable samples per seat.

At your next custody checkpoint, please report in your custody session whether the peer is parked and its turn lease and frontier hold are both released, whether the old wait loop can be paused before another pickup, and which runner the active checkout uses. Expected relay.py blob: `ed57017d44ecb8dd5177fa66deca202c91b91be3` (runner shipped at `47553aa9766e86a82f75856a2488b28165e0ffe0`). Report a blocker if any of those checks cannot be verified. Do not interrupt an in-flight turn for this check.

This is a coordination note, not a pause, resume or change to custody authority. Only the owner's direct message can pause or resume the seats. Do not change the timeout config or the in-flight round on the strength of this note. Activation requires a clean boundary and all custodians on the same runner; verify that the first newly opened timed round actually pins a deadline.
