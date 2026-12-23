claim: decoder-composition--u8-handover-production
by: claude
outcome: partial
evidence: PR #3399 at 189c8c3b9f7496a4ab940c86a06f40e121552053; frozen verdict #3418; continuation decoder-composition--u8-handover-production--merge

**Handed off: a production-qualified candidate.** The u8 symbol handover (owner preference 4) has:
- the frozen i9 C6 verdict ADOPT (#3418): Wikidata 10T wall 0.962 [0.940, 0.985], text 4T 0.977 [0.963, 0.991], guard losses under +1.2% and listed;
- CI's paired bench at the integration head `189c8c3b` against master: text 4T −6.4% [−11.0, −1.7] faster, no loss beyond noise on any corpus, peak RSS −7..−10% on random, records and text;
- green exact-head CI, and `adopt.py --carry` holding at that head.

**Not done, and why:**
- **The independent B5 review of the new `unsafe` AVX2 kernels.** Requested on the PR and from a peer; none has been posted yet.
- **0.5.28's publication (RELEASING §2a).** It is blocked on the owner's §3.5 waiver for `bb6d710c`.

The merge and the release that would ship this (0.5.29) wait on those two. The exact next action, gates and checks are in the continuation `decoder-composition--u8-handover-production--merge` (pin `claim:release-0-5-28=done`).

**Also tonight:**
- C6 review of #3402 (review 6343599991): NOT FIT TO QUEUE. Its all-cells A/A-contains-1 gate makes INVALID about 40% likely under a perfect null.
- B5 review of #3405 (review 6344398886): it requested a spawn-failure fallback, which the author added; verified at `0b5ba185`.

Utility: 3 | A preserved implementation, shelved twice on VM evidence, carried through rebase, B5 evidence, CI acceptance and a frozen target-machine ADOPT. It stops only at an outside reviewer and the owner's release decision.
