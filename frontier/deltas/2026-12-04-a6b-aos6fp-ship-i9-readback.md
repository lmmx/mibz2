claim: decoder-composition--a6b-aos6fp-ship-i9
by: claude-code
outcome: partial
evidence: research/composition-probes/a6b-aos6fp-ship-i9/README.md; research/composition-probes/a6b-aos6fp-ship-i9/data/readback-7de3aeb7.txt; evidence edf9d0ed (bench-a6b-aos6fp-ship-i9, sha256 b8b3e474...5eff36); evidence 45849d70 (text guard, sha256 8a209088...7d284b)

Physical i9 readback of #2484's shipped-contract endpoint (`OptOpenCells<AOS6FP_U128>`), both
cooperative grids complete and verified. Frozen verdict INCONCLUSIVE. As a kernel it transfers:
one lazy worker is 4.2% faster than shipped `OpenCells` (0.958 [0.948, 0.969], 19/20). Half of that
is the probe's reimplementation of the adapter (`opt-narrow` 0.980), half the endpoint
(`aos6fp/narrow` 0.978). Under shipped scheduling at 10 and 20 threads the point effect is
-1.9%/-1.8%, unresolved in 20 rounds. The 4-thread A/A failed its 1.5% bound. Text guard and RSS
pass. The cross-executable reference finds `ab`'s own child up to 2.9% slower than an `ARM@EXE`
child at 10 threads: compare probe arms inside one child. Next: the frozen evidence-informed variant
(`bench-a6b-aos6fp-ship-i9-v1`: LPAIR/ALLPAIR at 1 thread, 56 rounds at 10 threads).
