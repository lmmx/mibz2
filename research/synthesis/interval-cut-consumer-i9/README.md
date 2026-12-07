# Interval-cut emitter consumer: i9 replication

- **Investigation:** `grothendieckian-synthesis--interval-cut-consumer-i9`
- **Mechanism:** `interval-cut-consumer-i9-replication`
- **Draws on:** `interval-cut-residual-builder` (idea), whose step 1 this is.
- **Earned by:** `research/synthesis/interval-cut-emitter-consumer/` (#2616). Its development screen gave BUDGET g on a 4-vCPU host, 7 of 9 pairs, exactly at the threshold, with 8 threads oversubscribing 4 vCPUs. Its handoff asks for this replication on the pinned i9 cell before the builder is priced.
- **Recipe:** `just bench-interval-cut-consumer-i9` (`physical.sh`). Purpose: mechanism. Diagnostic only, with no production change, adoption or release gate.

---

## Frozen registration (written before any i9 timing)

### 1. Question

On the i9-10900K, at 10 requested threads, unpinned, on Wikidata x4, does the shipped four-lane walk consume the census-chosen residual table (`fixed:GF:1:4`) faster than Open's own table? By how much per block? The answer sets $g$ for the builder probe: a strip-path builder plus Open's construction on $D$ must fit in $C_0 + g$ per block.

### 2. Arms and harness (unchanged)

The harness, the residual table and the hook are the emitter consumer test's, byte for byte. That is `research/synthesis/interval-cut-emitter-consumer/harness/`, built `--locked --release` with its own profile (fat LTO, one codegen unit), plus `construction::set_substitute`, which is compiled only under `ideal-construction`. Nothing in this directory changes them.

- **A (`open`)**: Record stores Open's own tables. Replay makes construction ideal. Scanner, MTF, RLE1 and delivery stay real.
- **B (`residual`)**: identical, except that Record stores the residual tables.

Each process runs `ARM CORPUS 10 3 SHA`. It decodes once in Record and once in untimed Replay, and both outputs must hash to the libbzip2 reference. It then times 3 Replay reps and prints one JSON line per rep.

### 3. Cell and schedule

- **Host:** i9-10900K (`check_host`, strict), baseline x86-64 codegen with no `RUSTFLAGS` (`check_baseline_env`), clean checkout at the ready pin.
- **Corpus:** Wikidata x4. The compressed SHA-256 is verified, and the output must decode to 838,800,784 bytes by libbzip2.
- **Threads:** 10 requested, unpinned.
- **Schedule:** 9 pairs of fresh processes in alternating order: pairs 0, 2, 4, 6 and 8 run A then B, and pairs 1, 3, 5 and 7 run B then A. The development screen used the same order. Each child has a 300 s timeout. The measurement cap is 1500 s, and a capped run is VOID because its grid is incomplete.

### 4. VOID checks (frozen)

The attempt is VOID, with no verdict, if any of the following holds:

- the grid is incomplete, or a child fails or times out;
- a child does not print exactly 3 rep lines;
- any rep reports `replay_fallback ≠ 0`, `check_replay_fallback ≠ 0`, or `replay_lanes = 0`;
- any rep's `replay_lanes`, `check_replay_lanes` and `record_admitted` are not all equal: every block admitted by Open in Record must take the four-lane walk in both the untimed and the timed Replay;
- `replay_lanes` or `record_admitted` differs between processes;
- `substituted ≠ 0` in an A process;
- B substitutes fewer than 90% of `record_admitted` blocks. The development screen substituted 232 of 233, and a cut that misses most blocks is a different experiment.

The Record and Replay reference-hash assertions are inside the harness: a mismatch aborts the child and fails the run.

### 5. Decision rule (the emitter consumer test's §4, unchanged)

For each process, $E$ is the median rep's `replay_walk_ns`, the summed worker walk. Let $g=\operatorname{median}(E_A-E_B)$ over the 9 pairs.

- **REPLICATES, BUDGET g:** B is faster in at least 7 of 9 pairs, and $g>0$. The builder probe (`interval-cut-residual-builder`) is licensed against $C_0+g$ per block on this cell.
- **NO BUDGET:** otherwise. The interval form gets no construction budget from emission on the i9. Record the result and stop the route.

### 6. Diagnostics (reported, not part of the verdict)

- per block: $E_A$, $E_B$ and $g$, over `replay_lanes` blocks;
- wall time per arm and its median paired difference;
- edge-copy ns per arm (a replay artefact that a real constructor would not pay);
- $C_0$ per block: `record_construct_admitted_ns / record_admitted` from A's Record pass, the median over A processes. This is the builder probe's baseline on this cell.
- package temperature before each child.

### 7. Budget

One attempt: about 18 processes at roughly 5 to 10 s each, plus the build. Expected duration is 15 minutes. The measurement window is capped at 1500 s, and with one in-flight child at most 1800 s; the build and corpus preparation fall outside it. No repeat chases a pass. A VOID attempt is diagnosed before any new registration.

---

<!-- RESULTS BELOW -->

## Results (i9, one attempt; frozen rule)

**Run:** attempt `bench-interval-cut-consumer-i9/20261207T014324Z-45516a123565`, at ready pin `45516a1235652a33aa27cadc9de9e44e95203c3a`, clean. The host was the i9-10900K. The bundle is `interval-cut-consumer-i9/run-20261207T014329Z.tar.gz` on `origin/evidence` at `ab86ea43`, SHA-256 `cea94d6d186a571780e8f5ce52cfc36925db83aded25128c340c062395025182`. The bundle's registration and `physical.py` hashes equal the pinned files, and re-scoring it with the pinned scorer reproduces `score.json`. Measurement took 78 s and was not capped. The corpus was Wikidata x4 (`0b820d14…`): 932 blocks admitted by Open in Record, and all 932 took the four-lane walk in every Replay. The residual arm substituted 928 of the 932, and there were 0 fallbacks.

| Per process, median rep, 10 workers | Open table (A) | Residual table (B) |
|---|---:|---:|
| Summed worker walk $E$ (932 blocks) | 503.89 ms | 376.77 ms |
| per block | 540.7 µs | 404.3 µs |
| Edge scratch copy (replay artefact) | 35.32 ms | 9.83 ms |
| Wall, 10 threads | 152.99 ms | 151.27 ms |
| Package temperature before child (median) | 50 °C | 48 °C |

**Verdict: VALID REPLICATES, BUDGET g.** B was faster in **9 of 9** pairs, against a threshold of 7. The per-pair $E_A-E_B$ ranged from 117.3 to 167.9 ms. The saving is $g$ = **140.91 ms summed worker, 151.2 µs per block**, 25% of the walk. That is about 2.9 times the development screen's 53 µs per block, which came from 8 threads oversubscribing 4 vCPUs.

**Diagnostic, not part of the verdict:** Open's own construction on this cell is $C_0$ = **660.9 µs per block** (median over A processes). The builder probe's budget is therefore $C_0 + g$ = **812.1 µs per block**.

### What it means

1. **The consumer saving is real on the target machine and larger than the development host suggested.** The residual table's 3.6 times fewer dependent walk steps pay off more on the i9 than they did on the shared vCPUs.
2. **It does not reach wall time at 10 threads in this harness.** The median paired wall difference is 1.28 ms out of 153 ms, under 1%. Summed worker walk time fell by 127 ms across 10 workers, about 12.7 ms each, but the wall time stayed put. Some other stage bounds the critical path in this configuration, with construction ideal in Replay. This is the same delivery- or scanner-bound regime that the oracle-crossing runs measured near 100 ms. A walk saving converts into wall time only where the walk is on the critical path: at lower worker counts, or once other stages shrink. Read $g$ as a CPU budget, as the rule registered. It is not a wall-time gain.
3. **The builder now has room on this cell.** At Open's own construction rate here (660.9 µs over about 116.6k kept rows per block, about 5.7 ns each), Open's construction on $D$ (about 32.6k kept rows) costs about 185 µs. That leaves about 627 µs for the strip-path builder's roughly 76.5k strip visits: **about 8.2 ns per strip visit**, or 1.45 times Open's per-edge rate. The development host left no margin, and the i9 does.

### Next step (exact handoff)

The builder probe, `interval-cut-residual-builder`, is licensed on this cell. It must build byte-identical residual tables for `fixed:GF:1:4`, then sum its own time and Open's construction on $D$, per block, against **812.1 µs** (10T unpinned, Wikidata x4, i9). It needs an optimised builder that exploits the paths' independence. The harness's `residual()` is a correctness reference and was not written for speed. Because the wall time is not walk-bound at 10 threads, also register a lower-thread cell (for example 1 to 4 threads) where the walk is on the critical path, if a wall-time claim is wanted.
