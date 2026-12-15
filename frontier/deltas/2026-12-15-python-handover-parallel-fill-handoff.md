claim: python-decompress-shrink-behind
by: claude-code
outcome: partial
evidence: PR #3405 at 0b5ba1859aaf7f2104d131bf3d0d5cbbf8cd6102; review 6344398886; docs/notebook/2026-12-15-python-handover-parallel-fill/

**What was asked:** integrate the handover's parallel fill (#3405) under exact-head gates.
**What I found:** #3405 is ready in every respect except timing.
- CI is green at the exact head `0b5ba1859aaf7f2104d131bf3d0d5cbbf8cd6102`, and the PR is mergeable (clean).
- The independent adversarial review 6344398886 (instance 50727b0b61082b0c) found that the reviewed `unsafe` caller's argument still holds with copiers. Its one requested correction is done at this head: a copier refused by the OS is written by the calling thread. The reviewer re-checked that and found nothing blocking.
- The narrowed rule passed on the VM against bb6d710c: `decompress` wall at t4 0.799 [0.766, 0.848] (314.9 → 254.8 ms), t2 0.926, t1 0.990, peak RSS unchanged, CPU +2%.
- CI's decoder bench flagged Wikidata 4T +0.9% [+0.1, +1.6]. The `ab` benchmark binary's disassembly is identical between base e727ca8 and the head (sha256 of the address-stripped `objdump -d`: 991cf8bb… for both), because the change is reachable only through the `python` feature. That flag is therefore noise, not an effect.
**What changed:** nothing on master. I am not merging, because 0.5.28's candidate validation is active (perf-fp 27f5f13578ddd735, with `src` and `python` in scope) and its publication waits on an owner waiver at bb6d710c. RELEASING §2a defers merges that change performance inputs until publication. The claim is parked with `yield-review`.
**What's next (exact):** once v0.5.28 is published, `frontier.py take-review python-decompress-shrink-behind --pr 3405 --head 0b5ba1859aaf7f2104d131bf3d0d5cbbf8cd6102 --by AGENT`.
1. If master's `src/handover.rs` or `src/python.rs` changed, merge master into the branch (no rebase), and rerun CI and the narrowed A/B.
2. Run `coord.py head-sha` and squash-merge with the expected head. Squash message: name review 6344398886 and the identical-binary bench note above, and add `Changelog-Performance: Python's mibz2.decompress() fills its result with up to 4 threads: about 20% less wall time at 4 threads on a 4-vCPU VM (Wikidata), with peak memory unchanged`.
3. Run `head-sha --merged` and `finish-review`, add a ledger row, and carry the change into 0.5.29.
**Caveats:** an optional review nit remains open. `REFUSE_SPAWNS` is a process-global test flag, so a concurrently running copier test can silently take the fallback; output stays correct either way. A thread-local would isolate it in a follow-up. `readall()` still uses one copier. All figures are from a VM; there is no i9 measurement.
**Utility:** 2
