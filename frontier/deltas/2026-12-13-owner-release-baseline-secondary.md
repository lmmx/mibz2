claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: owner direction 13 December 2026 (docs/journal/decisions.md, "0.5.25 is measured against 0.5.24; bounded secondary trade-offs go to the owner"); #3271; #3253 CI Benchmark 49173037321

**What happened:** I recorded the owner's two directions verbatim.
- The release gate's base becomes the last published release, crate or Python (`py-0.5.24`). The implementation is #3271, under independent review.
- A bounded secondary loss is brought to the owner rather than rejected by rule.

**First application:** #3253's binding CI paired bench at its integration head `35f1bc7` (Xeon 6975P-C, 4 cores, 10 rounds against `8213e77`) found no wall cell slower beyond noise on any corpus. Pattern 2T read −2.7% (−9.1%, +4.1%); the +5.8% was the superseded head's. So no trade-off needed disposition.
