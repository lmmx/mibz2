# x4-dig lens `audit-alignment`: re-opening default-build verdicts

Run 20261217T204856Z-ac351a, owner direction of 17 Dec 2026. Research only: no `src/`
change, no i9 or workstation run. Branch `research/x4-dig-audit-alignment`.

## Host and pins

- VM: 4 vCPU `Intel(R) Xeon(R) Processor @ 2.10GHz`, family 6 model 207 (0xCF, Emerald
  Rapids), stepping 2, 48 KiB L1d, 2 MiB L2 per core, 260 MiB L3, AVX-512/AMX. **This is
  not the 2.30 GHz Skylake-family VM #3630 measured.** Emerald Rapids is outside Intel's
  JCC erratum (which covers Skylake-derived cores), as is the i9-10900K stepping 5
  (#1119, dead-ends row 47). No hardware PMU is exposed (`perf_event_open` ENOENT), so
  instruction counts come from Cachegrind.
- rustc 1.99.1. Corpus `corpora/wikidata.bz2` SHA-256 `82f65ace…c29915`, x4 = 838,800,784 B.
- Base: tag v0.5.33 = `3271d52f660922c0d5d08856b407fa67e069f665`. Its `src/` is identical
  to #3629's pin `457d32c0b932` (`git diff --stat` empty), so #3629's `stage.py` arms apply
  unchanged. Arms staged by `oscp/stage.py` (copied from #3629 head `01b389f0`, plus arm H).
- Builds: default `cargo build --release --locked` and JCC-32B
  `RUSTFLAGS="-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp"`.
- Every binary passed `oscp verify` at W=4 and W=1: 838,800,784 B byte-identical to serial
  `mibz2::decode` per copy, and 11/11 malformed-input ErrorKind parity cases.
- Timing: `tools/run_pairs.py`, fresh process per (arm, build), order alternating each round;
  each process checks its warm-up output length and hash, then times REPS calls with
  `getrusage` around the call (in-API user+sys) and `Instant` (API wall). `tools/score.py`
  gives per-round paired ratios against `Q` of the same build, median and bootstrap 95%.

## Round 1: #3629 P0 (hoisted paired-gap) and its relatives

(in progress)
