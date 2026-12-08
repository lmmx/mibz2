claim: ideal-parts-model-renewal
by: claude-code
outcome: partial
evidence: #2760 (aec91bad); #2769 (ebaec663); refs/tags/ready/bench-ideal-screen -> ebaec66307e554ae36789f83ec220ef1a539b6d6; run-signal run 47958666466; wait/ideal-parts-model-renewal--read-ideal-screen-s6

**What was asked:** restore current paired ideal-parts evidence, starting from the 0.5.24 lockfile fix.
**What I found:** the lockfile fix was necessary but not sufficient: the driver's frozen fingerprint guard needed a new pre-data registration (s6) for the 0.5.24 default.
**What changed:** admitted the claim (#2760); merged #2769 (lockfiles, s6 registration, driver, queue line) on green checks with exact-head gates; verified fingerprint `98f3f37a…` at merge commit `ebaec663`; dispatched `run-signal.yml` ready and confirmed the tag landed there; declared continuation `read-ideal-screen-s6` on the exact evidence pin; card to blocked.
**What's next:** the i9 run (queue had no other runnable entry), then digest verification, scoring, independent raw-control review and the receipt, under the continuation.
**Caveats:** physical i9 state is unknown from here; a queued tag is not a run.
**Incidents:** none
**Utility:** 2 | supplies the starved workstation queue with the stale model's renewal on the shipped default.
