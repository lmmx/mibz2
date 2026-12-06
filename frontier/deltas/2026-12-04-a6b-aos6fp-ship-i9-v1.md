claim: decoder-composition--a6b-aos6fp-ship-i9
by: claude-code
outcome: partial
evidence: research/composition-probes/a6b-aos6fp-ship-i9/README.md; research/composition-probes/a6b-aos6fp-ship-i9/data/readback-v1-e77fb2fd.txt; evidence bf4a22af (bench-a6b-aos6fp-ship-i9-v1, sha256 40c45a12...d0e960)

v1 of the i9 endpoint screen (784 runs, verified grid). By its frozen rule: at 10 threads under
shipped scheduling, no gain resolved for `OptOpenCells<AOS6FP_U128>` (0.984 [0.968, 1.0006], A/A
1.000); at one lazy worker neither sibling endpoint beats it (LPAIR tie, ALLPAIR +0.6%), and its
kernel gain replicates (0.959 [0.953, 0.964]). The cross-executable gap replicates: `ab`'s native
child is 2.0% [0.4, 3.6] slower than an `ARM@EXE` child at 10 threads (2.9% in the first attempt),
so screens should compare probe arms inside one child. Post hoc, LPAIR at 10 threads reads 0.977
[0.960, 0.994]; v2 (frozen, 96 rounds at 10/20 threads) is its pre-registered confirmation. The
three evidenced queue rows are removed; v2 is queued.
