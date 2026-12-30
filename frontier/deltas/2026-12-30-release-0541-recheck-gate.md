claim: release-0-5-41
by: claude-code
outcome: partial
verdict: gate-change-proposed
evidence: bench/test_release_recheck.py (14 cases, one over a scratch repository and evidence branch); bench-release-0538-text-8t-i9/20261225T194518Z-e9d50b7c8395-batch-0007.tar.gz read by the new code gives that run's published 0.9975 [0.9942, 1.0007]

# The release gate can read 0.5.41's recheck, and still records the preflight as a FAIL

`release_preflight.py verify` refused any release after a VALID FAIL, short of a waiver line. Louis chose to teach it to read a cleared, registered recheck instead (`docs/journal/decisions.md`, 12:32 UTC).

- **When this was written:** while the recheck was running (started 11:59 UTC), before any of its timings were read. The 1% half-width and "slower beyond noise" are the rule `score.py` froze in #4178.
- **What it adds beyond that rule:** the owner's authorisation line, exactly one attempt and no other recipe on the pair, the candidate's own source at the run's commit, the preflight's file, compiler, placement and settle, balanced order, and at least 320 rounds.
- **One small difference:** the gate computes its own Student t for 639 degrees of freedom, where `score.py` fixes 1.964. The interval ends differ by under 0.0001. Both must clear before 0.5.41 is published.
- **What it does not do:** it sets no verdict from the receipt's text, passes no other failed cell, and leaves the waiver route and the release chain as they were.
- **What its review changed:** at c4c1e0d7 a second recipe on the same cell, or an evidence branch that could not be fetched, hid a second attempt (review 6560501405). Both now refuse the release, each with a test.
- **How it judged 0.5.41:** its recheck reads STANDS, 1.0036 [1.0011, 1.0061], and this code refuses it. 0.5.41 is published by Louis's own exception instead (`docs/journal/decisions.md`, 13:15 UTC).

incidents: none
