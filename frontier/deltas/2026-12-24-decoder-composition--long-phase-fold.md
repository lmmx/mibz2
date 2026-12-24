claim: decoder-composition--long-phase-fold
by: codex
outcome: done
evidence: research/composition-probes/long-phase-fold/README.md, PROTOCOL.md at e3a36880e, census at 24a518036, ceiling at 4611910b7

**STOP.** The direct speller knows the offset within a 64-byte CRC
group. At the same offset an unedited code can reuse its four-lane
interior summary without scalar CRC joins. In 116 unseen blocks 836,814
LONG visits reused a code, but only 56,662 reused a qualifying interior.
Even free spelling and CRC there buy a modeled 0.77% before overlap
and 0.64% after, short of the 1% whole-call rule. First-use construction
reads over twice the bytes saved. The charged sensitivity loses 0.61%.

All 233 Program captures agreed with a separate inverse, RLE1 and stored
CRCs, with all 431 blocks checked. The 2 n ceiling and edited dictionary
stand. No production change, malformed-stream differential, native
timing or i9 queue. Do not tune these lookup costs. A different scheme
would need to avoid the phase split or displace more spelling work.

**Incidents:** none
**Utility:** 1 | scopes aligned reuse with exact Program cuts and a reproducible lane-jump oracle
