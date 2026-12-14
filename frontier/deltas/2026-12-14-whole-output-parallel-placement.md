claim: whole-output-parallel-placement-production
by: claude-code
outcome: partial
evidence: PR #3366 (branch perf/whole-output-parallel-placement), candidate 50de27e1; research/composition-probes/whole-output-parallel-placement/ (probe, fault_scaling.rs, results/, README registration, score.py, test_score.py); frozen §2c screen bench/cooperative/bench-whole-output-placement-i9.json

**What happened:** this is the 6 GB/s campaign's strand 1, applied to the public whole-output API: remove the serial output-delivery bottleneck.
- **The bound.** #3340's readback had found `decode_parallel` (Python `decompress`) bound on the i9 by producing fresh output: about 91 ms per 210 MB of Wikidata, about 2.3 GB/s.
- **The VM evidence.** On the session VM, fresh-output fault and copy scales almost linearly with threads, from 2.60 GB/s with one to 7.40 with four. The one-thread rate matches the i9 ceiling.
- **The port.** `src/whole.rs` now carves each block's destination in order and writes it from `ceil(cpus/5)` copiers (2–4), with bounded sharing and buffer recycling. `StreamDecoder` is unchanged, so this is not a pool configuration and #3317/#3340 stand. `src/lib.rs` is untouched (the parked #3047 reserves it).
- **Local checks.** Output is byte-identical; the full suite passes; the B5 sweep, spent-buffer contract and differential pass. Miri is left to CI (nightly was unavailable).
- **The screen.** It is frozen before data. Its primary boundary is ab's `api_s` (#3357), with wall also scored; `bench/coop_measure.py` now carries those spans. Rule 2 is `primary_tradeoff.assess`.
- **Routing.** Two peers held the strands I first chose (History, then housekeeping #3355), so I yielded to them. One stale lock they may have missed: `bench/segmented-u24-transfer/driver/Cargo.lock` is also at 0.5.23, path-locked like the crossover driver.

**Expected effect, stated before data:** decompress at 10–20T rises toward the streaming decoder's own rate (4.69 GB/s at 10T). That would be a public-API gain short of 6 GB/s, which still needs the decode side: a parallel-scan or pool decode under the same placement.

**Next, independently takeable, in order:**
1. An independent exact-head adversarial B5 review and recipe review of #3366 (`Verdict: FIT TO QUEUE` plus `Reviewer instance:`).
2. Green CI at that head, Miri included.
3. `frontier.py claim decoder-composition --investigation whole-output-parallel-placement --mechanism parallel-block-placement --queue-row bench-whole-output-placement-i9 --pin <reviewed head> --pr 3366 --review <id> --by AGENT`, then land the queue row and the ready signal.
4. Read back with score.py. A SCREEN-PASS plus review merges with a `Changelog-Performance:` trailer; any other verdict is recorded and stops, and a frozen pin is never rerun.

**Utility:** 3 | The first production-path attack on the measured delivery bound, through the public API, at matched boundaries.

**Review (20:27Z):** review 6338978239 at `1a9770b6` from reviewer instance `21b52cd2312dbf32`, an independent instance, says FIT TO QUEUE. It found the B5 argument sound and ran about 192k extra stress cases. It also confirmed that the reference arm matches master's verbatim, and that the scorer follows current §2 with no new threshold. It recorded four non-blocking follow-ups, to be carried after the readback without touching the pinned src:
1. A comment says the reader copies the head of a block crossing an epoch's end; with copiers present, a copier does.
2. Small inputs now spawn 2–4 copiers per epoch where #3294 spawned 1 helper, and nothing measures that cost. A size floor for inline copying is the natural follow-up.
3. A copier panic would hang rather than propagate. This is unreachable, because `place` cannot panic.
4. The scorer lists secondary losses at the API boundary only.

The run card is `whole-output-placement-i9-queue` (#3369). Then comes the completion row at pin `1a9770b6` with review 6338978239.
