# bench-worker-resident-decode-i9: the flagship's one i9 run

*Claim `worker-resident-decode` (owner amendment, 18 December 2026; research only, decides
nothing in production). Rule R6: the VM stage cleared the kill rule (../README.md), so the
10-worker question goes to the i9, pinned to the prototype branch's SHA with feature
`worker-resident` on.*

```sh
just submit bench-worker-resident-decode-i9      # about 1.5-2 hours; one tarball back
```

## What it runs

The harness (`../harness`, consumers from consume-in-worker-cache unchanged) built from a copy
in the attempt's build directory against this checkout with feature `worker-resident`, twice:
**default** and **jcc32** (`-C llvm-args=-x86-branches-within-32B-boundaries`). Corpus:
Wikidata ×4 (`corpora/wikidata.bz2`, SHA-256 `82f65ace…`, four times: `0b820d14…`, 838,800,784
bytes out), built from the `bench-data` windows if absent. Threads 1, 4, 7, 10, unpinned.
Consumers: `none` (counts bytes), `hash` (CRC-32C), `nl` (newline index), `tok` (JSON
structural tokeniser). Arms, each a fresh process:

| arm | what |
|---|---|
| `base` | shipped `decode_parallel`, then the consumer over the whole output (decode-then-consume) |
| `lent` | shipped `StreamDecoder`, each block consumed on the calling thread after `read_block` (no destination) |
| `res:2` | resident decode, two arenas a worker (the design's default) |
| `res:4` | four arenas a worker |
| `res:0` | resident drain with the shared pool's buffers (arena off) |
| `resof:2` | `res:2` with the owner-first hand-off (iteration 2) |

Per (build, arm, consumer, threads), three repetitions in rotated arm order (`base` and `res:2`
swap places on even repetitions), each a 1-call and a 6-call process. From the 6-call
process's repeat calls: wall, CPU, minor faults and the share of blocks drained by their own
worker (medians). Per repeat call, from the difference of the two processes: `perf stat` core
counters and, if `perf stat -a` may count them, memory-controller bytes less the idle rate. The
run voids first unless every arm, consumer and arena count is exact at 10 workers against
sequential references over `decode`'s bytes, and the ordered output equals libbzip2's.

## Rule (frozen here, before the run; scored by `score.py`)

- The claim's kill rule, per consumer: **KEEP** the consumer if `res:2` / `base` wall at 10
  workers, paired within a repetition and the median over the three, is at most 0.915 in both
  builds; otherwise it **FAILS**. The claim is **KILLED** if no consumer is kept, and **KEEP**
  otherwise (a failing consumer recorded as failed). `none` and `tok` already failed the VM
  stage's early-kill rule at the measured version, iteration 4 (../README.md, "Verdicts"):
  they are measured and reported, and can never be kept here; `hash` and `nl` decide. **VOID** if any planned cell (6-call or 1-call) is missing or failed;
  every binary call runs under a 900 s timeout, and one that fails or times out voids the run.
- Reported, deciding nothing: every arm against `base` at every worker count; `lent` against
  `res:2` (whether residence adds anything to the absent destination); `res:0`, `res:4` and
  `resof:2` against `res:2`; scaling efficiency; memory-controller bytes per output byte at 10
  workers against the frozen prediction (resident at most 0.5, `base` at least 1.5;
  ../DESIGN.md); owner share; faults and instructions per output byte.
- No rerun to change a verdict. A void run may be repeated once its cause is fixed.
