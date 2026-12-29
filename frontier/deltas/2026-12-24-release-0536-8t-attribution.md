claim: release-0-5-36
by: claude-code
outcome: partial
evidence: origin/evidence 59c7d4b6 release-preflight/20261224T060616Z.tar.gz, sha256 1486e3253fed090c2641cbb827e92436d69bf9519d8b827d0bf31ce7d106fe82 (recomputed); research/release-0536-attribution/README.md

# 0.5.36's loss at 8 threads: the same instructions, the same CPU time, longer waiting

This follows [the readback of the failed preflight](2026-12-24-release-0536-preflight-fail.md). `release_preflight.py judge`, rerun offline, gives the recorded VALID FAIL. The verdict stands.

- **Route:** six lazy workers and a scanner in both arms, from the thread names in the rows. The arm is `BzReader::parallel`, which never calls the function #3910 changed.
- **Work:** under callgrind on a VM, with three workers on the same kernel, each decoder function above 0.2% of the total executes the same number of instructions in both archived binaries, to within 22.
- **Placement:** `parallel_in_memory` grew by 177 bytes. The code after it moved by 192 bytes (87% of the instructions executed, alignment to 64 bytes kept) or by 176 (0.4%).
- **Time:** CPU in the failing cell is 1.0016 [0.9984, 1.0049]. Time spent runnable but not running rose by 0.67 ms [0.09, 1.26] a call, summed over threads. The same code gives 0.9963 [0.9881, 1.0044] at 10 threads.
- **Reading:** slower code should show as CPU time and at 10 threads, and shows as neither. That favours run-to-run variation in scheduling over code placement, but does not prove it.
- **A layout-restoring version exists.** Without redundant clamps, #3910's choice compiles to the old size, and 1,883 of 1,884 functions are byte-identical to v0.5.35's at the same addresses. It is not proposed for `src/`, since nothing shows that addresses caused the loss.

**Not done:** an i9 experiment that would separate the two (five binaries, 60 rounds, about 20 minutes) was prepared and dry-run on a VM. It was not queued, because it times `06f2cce2`, which the owner's decision retires without another measurement. It is ready to adapt if the next candidate fails.

**Next:** when #3628 is on master, pin that candidate, then the paired Benchmark, the feature review, the §5c sweep and one §3.5 preflight.

incidents: none
