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
