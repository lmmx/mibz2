claim: decoder-composition--a6b-aos6fp-ship-i9
by: claude-code
outcome: done
evidence: research/composition-probes/a6b-aos6fp-ship-i9/README.md; research/composition-probes/a6b-aos6fp-ship-i9/findings.tsv; research/composition-probes/a6b-aos6fp-ship-i9/data/readback-v2-0cd477b7.txt; evidence 911ef7d2 (bench-a6b-aos6fp-ship-i9-v2, sha256 e9ae8d2f...39ac9ea)

Physical i9 result for #2484's `Aos6FastPerCh` u128 per-character A6b endpoint, measured inside
shipped scheduling. As a kernel it is 4.1-4.2% faster than shipped `OpenCells` at one lazy worker
(two attempts). At 10 and 20 threads the pre-registered confirmation (v2, 96 rounds, A/A 1.006) reads
LPAIR 0.982 [0.970, 0.994] and 0.981 [0.970, 0.993]: LPAIR SHIPPED-SHAPE GAIN CONFIRMED. AOS6FP
reads 0.978 (reported), and the two forms tie. There is no RSS (<1%) or text-guard cost. About a third
of the one-worker gain is the probe's adapter reimplementation rather than the endpoint. Method
finding: `ab`'s native child runs 2-3% slower than an `ARM@EXE` child at 10 threads (two attempts),
so compare probe arms inside one child. Spend 1137.9 s of 3600. Next eligible action, outside this
investigation: port the dictionary into root `OpenCells`' endpoint under its ordinary claim, then a
C6 physical adoption run against its merge base. Queue rows retired; hold released.
