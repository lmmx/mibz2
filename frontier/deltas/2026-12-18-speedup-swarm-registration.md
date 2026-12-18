claim: none
by: antigravity
outcome: done
evidence: frontier/claims/{whole-output-provisioning,contiguous-large-output,cpu-identity-free-dispatch,zero-outq-transfer,mtf-dense-ranks-wikidata,instruction-count-ideation-round4}.toml; inputs #3699 (stage-counters-i9), #3698 (model-calibration done), #3696 (instruction-count-ideation round 3 done), #3694 (#3478 FIT TO QUEUE), #3693 (resident-vs-lent), #3628, #3635, #3485, #3505

**What was asked:** Register the 18 December speedup-swarm claims focused solely on full-decode throughput on the primary workload (Wikidata x4 on the i9) and the contiguous whole-output API, applying the registration test and reconciling CODE RED blockers (#3478, #3628, #3635).

**What was registered (open claims 19 -> 24 of `max_open_claims = 25`):**
- **whole-output-provisioning** (open, P1, production-track): three arms — (a) huge pages continuing #3478 and #3466 `mremap` `EFAULT`, (b) parallel pre-faulting of fixed-capacity direct contiguous output, (c) reusable output buffer API (`decode_into(&mut Vec<u8>)`, public API shape to `needs_louis` while (a)/(b) continue).
- **contiguous-large-output** (open, P1, production-track): reconciles PR #3628's missing-claim CODE RED blocker and lineage; correctness/memory first, then >1 GiB i9 confirmation (`bench-contiguous-large-output-i9`).
- **cpu-identity-free-dispatch** (open, P1, production-track): reconciles PR #3635's missing-claim CODE RED blocker and lineage (sequencing with #3397's expired integration hold on `src/parallel.rs`/`src/lib.rs`); measured properties only, no i9 regression.
- **zero-outq-transfer** (open, P2, research): audits surviving non-superseded parts of #3485 (`U3_full` / transfer cuts) on v0.5.33 Qbase against #3501 and dead-ends rows 177/181, then runs one frozen paired i9 comparison to decide transfer or stop.
- **mtf-dense-ranks-wikidata** (open, P2, research): censuses Wikidata/text MTF ranks and tests #3505's dense-rank buckets actually active on Wikidata/text (where #3505's compact-Column selector fired on 0/483 primary blocks) before any i9 spend.
- **instruction-count-ideation-round4** (blocked, P2, research): unblocks when `stage-counters-i9` merges its i9 per-stage counters; carries forward #3696 (round 3) + #3698 (`model-calibration`) and adds Huffman (~1.4M Ir) with the verbatim PROTOTYPE STANDARD for survivors.

**Already on master (not duplicated):**
- Item 4 (`i9-stage-profile`): already registered as `stage-counters-i9` (open, P1) in #3699.
- Item 7 (`model-calibration`): already `done` in #3698 (`NOT CALIBRATED` on L3 exposure; settlement and `F = 0.131` spill price stand).
- Item 8 (round 3 `instruction-count-ideation`): already `done` in #3696 (16 ideas, 0 survivors; elimination step is link-chain-bound).
- `worker-resident-decode`: merged `done` in #3700 (unblocking `worker-resident-decode-followup` and `interleaved-walks` for admission).

**Claims needing a later `swarm` and their triggers:**
- `instruction-count-ideation-round4`: triggered when `stage-counters-i9` reaches `status = "done"` on `origin/master`; survivor prototype claims follow when round 4 registers them.
- Production follow-up to `zero-outq-transfer`: triggered only if its frozen paired i9 rule returns TRANSFER.
- Production follow-up to `mtf-dense-ranks-wikidata`: triggered only if Wikidata clears the 8.5% VM floor and a subsequent i9 run clears.

**Incidents:** none.
**Utility:** 2 | Reconciles #3628/#3635 CODE RED registration blockers, avoids duplicating #3696/#3698/#3699, and opens the full-decode speedup claims within `max_open_claims = 25`.
