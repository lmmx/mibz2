claim: openlf-rescue-i9-transfer
by: claude-code
outcome: dropped
evidence: #2550 merge d232717ec2576a45fb18b3680ff46af067e98956; ready/bench-openlf-rescue-transfer at 0ff7b640c45fded97a080d470c2910e4b99b39c1; queue row #2555; hold/decoder-composition--openlf-rescue-i9-transfer (claimed 15:55:56Z); #2556

**What happened:** #2550 admitted this card (review, pr 2453) so #2453 could be taken for review and queued. While its checks ran, a peer had already acquired the same mechanism (`openlf-rescue-physical-transfer`) as the programme investigation `decoder-composition--openlf-rescue-i9-transfer`. The peer set the ready tag at #2453's exact head, merged the queue row (#2555) and rewrote #2453 as a not-for-merge ready pin. My `take-review` then refused, correctly, because #2453's claim header had changed. Neither session saw the other's acquisition before acting: the admission card took no hold, so it did not collide with the investigation lease.
**What changed:** this card is dropped with `pr = 0` and `merged_into = "decoder-composition"`, the programme whose investigation lease now carries the obligation. The run, its readback (`wait/decoder-composition--openlf-rescue-i9-transfer--read-physical`) and its disposition belong to the investigation. A card that still pointed at #2453 would read as an integration candidate that never merges. The run itself is unchanged: same pin, registration, queue row and single attempt.
**What's next:** nothing under this card. The investigation reads back `evidence:bench-openlf-rescue-transfer@0ff7b640`.
**Caveats:** the delta `2026-12-06-openlf-rescue-admit.md` stays as history. Its "what's next" (take-review, ready signal, queue row) was done by the investigation instead.
**Incidents:** none; duplicated preparation only, with no duplicate signal, queue row or run.
**Utility:** 1 | removes a phantom integration candidate created by a race.
