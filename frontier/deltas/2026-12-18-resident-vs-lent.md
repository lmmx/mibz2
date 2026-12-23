claim: resident-vs-lent
by: claude-code
outcome: done
evidence: evidence e5597b6b1bc4 worker-resident-decode-i9/run-20261218T163334Z (sha256 333562eb…0daa, pin 4e8c3977); research/explorations/resident-vs-lent/

**What was asked:** review the queued i9 recipe bench-worker-resident-decode-i9 before it ran, so it decides resident decode against the shipped lent API and attributes the gain.
**Found:** the row had already run (16:33-17:15Z, exit 0, 25/25 exact; frozen KEEP for hash and nl against decode-then-consume) before the claim reached master at 17:55Z, so under step (4) no addendum; both registration findings confirmed (the rule decides only res:2/base, its "reported" lent comparison is not printed by score.py; no arena-alone or fill-free arm).
**Result (reported numbers, deciding nothing):** res:2/lent wall at 10 workers, paired per rep, median: hash 1.0172 / 1.0143, nl 1.0149 / 1.0216 (default / jcc32); all twelve per-rep pairs above 1.0. The counterfactual second rule (<= 0.915) would read "no gain over the shipped lent API". The absent destination carries the whole gain (base ~219k faults and ~300 ms sys a call; lent and resident ~7k and ~25 ms); the arena costs about 1-2% (res:0 better than res:2); in-worker consumption helps only the consumer-bound tokeniser at 7-10 workers (resident 0.90-0.95 of lent), which the VM stage killed; fill-free unpriced (Ir/B within 0.02 of lent). DESIGN's resident <= 0.5 B/B memory-controller prediction fails (2.05-3.08; lent 1.11-1.31).
**Next:** the worker-resident-decode readback (wait/worker-resident-decode--read-i9) should cite this: the frozen KEEP stands, but it is not a gain over what ships. Any follow-up needs a question lent does not already answer (parallel in-worker consumption for consumer-bound callers).
**Utility:** 2 | Prevents a KEEP against decode-then-consume being read as an advance over the shipped lent API.
