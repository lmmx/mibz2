# Emitter consumer test for the census-chosen interval cut

- **Investigation:** `grothendieckian-synthesis--interval-cut-emitter-consumer`
- **Mechanism:** `interval-cut-emitter-consumer`
- **Base:** `origin/master` `afb94ece2bfd0d78fcb8238d31665a112548f722`, after the census (#2599).
- **Earned by:** `research/synthesis/interval-cut-position-census/`, held-out verdict EARNS EMITTER TEST for `fixed:GF:1:4` **only**.

---

## Frozen registration (written before any timing code existed)

### 1. Question

Fed the prebuilt residual of the census-chosen cut as an Open-format table, does the shipped consumer emit blocks faster than it does from Open's own prebuilt table, and by how much? The consumer is `lanes::walk`: four lanes from sixteen anchors, slab placement, mark transport and word expansion, followed by the worker's RLE1 and block CRC, with no free output offsets. The saving, if any, is the most a real residual constructor may spend per block and still break even at the consumer, before any scanner interaction. With no saving, this form has no construction budget from emission.

### 2. Residual table (exact)

For an admitted block with column $L$, primary $p$ and $G_F$ cut $I=[g_1,g_4)$:

1. Induce on $I$ as in the census, with maximal equal-word groups as tokens. A token's forward spelling is the reversed backward word. A literal group is its byte.
2. Apply **Open's own construction** to the residual column $D_I$: kept rows are D-runs of width ≤ 16 plus the transported mark. There is one code per traced bundle through thick D-strips, with no dedup, as in `Kernel::trace`, and a direct return uses the token's own code. A literal token keeps its byte code 0–255. Every other token gets one dictionary code.
3. An edge from kept rank $\mathrm{rank}(z)$ to $\mathrm{rank}(i)$ carries the forward bytes $\mathrm{spell}(D[y_k])\cdots\mathrm{spell}(D[y_0])\,\mathrm{spell}(D[i])$, where $y_0=\mathrm{LF}_D(i),\dots$ are the thick rows before landing at kept row $z$. Ranks are row order among kept rows. Words of at most 16 bytes are inline, and longer words take `LONG` slots into `spelling`. `bits` follows the shipped rule.
4. A block whose table fails `lanes::fits`, whose cut misses the marked cycle, or which Open refuses keeps Open's own table. These blocks are counted and reported.

**Paper estimate, structural and pre-timing** (`checker/residual_feed.cpp consumer`, the same table model; held-out 116 blocks):

| | Open on $L$ | Residual $D$, `GF:1:4` |
|---|---:|---:|
| edges $m$ (dependent walk steps) | 13,525,480 | 3,782,581 |
| codes (incl. 256 literals) | 223,367 | 1,550,326 |
| edges with inline words / LONG words | 12,653,036 / 872,444 | 2,784,478 / 998,103 |
| bytes emitted through LONG words | 84,299,701 | 89,030,250 |
| blocks admitted by `lanes::fits` | 116 | 116 |

The words of each column tile every block exactly, with Σ edge-word bytes equal to $n$. The residual walk takes 3.6× fewer dependent steps. It pays a dictionary about 7× larger (about 13.4k codes and about 214 KB of 16-byte slots per block) and somewhat more LONG copies.

### 3. Arms and measurement

A research-only hook under `ideal-construction` (`construction::set_substitute`) lets the Record pass store a substitute table, built from the block's run records, in place of Open's. Replay then feeds it to the unchanged walk.

- **A (`open`)**: record Open's own tables. Replay construction (`C`) only. Scanner, MTF, RLE1 and delivery stay real.
- **B (`residual`)**: identical, except that the stored tables are the residual tables of section 2.
- One arm per process. Before timing, an untimed hashed Replay pass must reproduce the reference output SHA-256 in **both** arms. Any mismatch voids the run.
- Recorded per process: timed-pass wall time, summed worker walk ns (`PhaseStats`), edge-copy ns, walk lanes and fallback counts, and blocks substituted.

### 4. Decision rule (frozen)

Primary quantity: per-process summed worker walk time $E$. Paired, alternating rounds are run in AB/BA order; a development screen uses ≥ 9 pairs. Let $g=\operatorname{median}(E_A-E_B)$ over pairs.

- **NO BUDGET:** B is not faster in at least 7 of 9 pairs (or the i9-equivalent majority), or $g\le 0$. The interval form receives no construction budget from emission. Record and stop.
- **BUDGET g:** B is faster in at least 7 of 9 pairs. The saving $g$, per block and in total, with wall time reported alongside, is the ceiling a real strip-path constructor must beat on the same cell. A development screen only licenses the i9 registration (`bench/cooperative/`). It is not a decoder claim.

### 5. Budget

Three active hours for implementation and development screen. Workstation time requires a separate cooperative registration. No production path changes; the hook compiles only with `ideal-construction`.

---

<!-- RESULTS BELOW -->

### Development screen parameters (fixed before the first timed pair)

The correctness run used `harness/`, the source in `src/ideal/construction.rs::set_substitute` and the hook in `src/open.rs::construct_and_record`. The corpus is the pinned `wikidata.bz2`, SHA-256 `82f65ace…9915`, with output SHA-256 `3f075e30…cdaf`. At 8 or 10 requested threads all 233 blocks take the Open route, and the residual arm substitutes 232 of them. Both arms reproduce the reference hash on Record and on untimed Replay, and every replay uses `lanes::walk` with 0 fallbacks. At 1, 2 or 4 requested threads this host routes no block to Open, so those plans are ineligible.

The screen runs on this development host: 4 vCPUs, Intel Xeon @ 2.30 GHz per `data/env.txt`, so 8 threads oversubscribe it. (Corrected after the screen; this section first said "AMD EPYC" by mistake.) It uses 8 requested threads and 9 pairs of processes in alternating AB/BA order, with 3 timed reps per process. Per-process $E$ is the median rep's `replay_walk_ns`. Wall time and edge-copy ns are reported alongside. The decision rule is section 4's. This host only licenses or refuses an i9 registration.

## Results

### Correctness

The residual tables pass through the shipped consumer unchanged. On the pinned corpus, 233 blocks take the Open route at 8 requested threads, and 232 receive the residual table. One block kept Open's own table under section 2(4). Each arm reproduces the reference output SHA-256 on its untimed Replay pass, after `lanes::walk`, RLE1 and the per-block CRC. All replays took the four-lane walk with 0 fallbacks. Mark transport is paid exactly: when the primary lies outside the cut, the table gains one virtual node that splits the edge word at the block's first byte.

### Development screen (frozen rule, 9 AB/BA pairs; `data/screen-dev.jsonl`, `data/screen-dev-score.txt`)

| Per process, median rep, summed worker time | Open table (A) | Residual table (B) |
|---|---:|---:|
| Replay walk $E$ (233 blocks) | 148.74 ms | 142.48 ms |
| per block | 638.4 µs | 611.5 µs |
| Edge scratch copy (replay artefact) | 23.44 ms | 7.04 ms |
| Wall, 8 threads on 4 vCPUs | 99.89 ms | 91.33 ms |

**Verdict: BUDGET g.** B was faster in **7 of 9** pairs, exactly at the threshold. The saving is $g=\operatorname{median}(E_A-E_B)$ = **12.35 ms summed worker, 53 µs per block**, about 8% of the walk. The residual walk takes 3.6× fewer dependent steps, but the walk barely moves. Its cost here is dominated by expanding and placing words: the same 104 MB of output, more of it through `LONG` copies, and a dictionary about 7× larger. Edge chasing is not what dominates. The wall difference (9.31 ms median) also contains the smaller edge copy, which a real constructor writing its own table would not pay. It is not counted in $g$.

### What the budget means (diagnostic, same host; `data/c0-diagnostic-dev.jsonl`)

Open's own construction on the same blocks, timed during Record, gives $C_0$ ≈ **1.12 ms per block** (median of 5 processes) and walk $E_0$ ≈ 0.67 ms per block. In the atlas budget $C_{\max}=C_0+E_0-E$, the interval form must therefore fit **both** its strip-path builder (on held-out, about 76.5k strip visits per block over about 13k independent paths) and Open's construction on $D$ (about 32.6k kept rows per block) into about **1.17 ms per block**. Charging a strip visit and a residual edge at Open's own construction rate (1.12 ms over about 116.6k kept rows, about 9.6 ns each) gives about 0.73 + 0.31 ≈ 1.04 ms. That is break-even within the noise. Against #2597's unoptimised range constructor (about 19 ns per strip visit on its host), it does not fit. **The form survives, on a thin margin**, if a builder exploiting the paths' independence (memory-level parallelism, no row directory) visits strips no slower than Open constructs edges.

### Next step (exact handoff)

1. **i9 replication of this screen.** Same harness and rule, on the pinned i9 10T unpinned cell, registered as a cooperative recipe (`bench/cooperative/`, purpose `mechanism`). This host oversubscribes 8 threads on 4 vCPUs, and 7 of 9 is the bare threshold.
2. **Builder probe**, only if (1) holds. Price, on the same cell, the strip-path builder for `fixed:GF:1:4` plus Open's construction on $D$, against $C_0+g$ per block. The idea claim is `interval-cut-residual-builder` (status idea).

No decoder improvement is claimed. The hook compiles only under `ideal-construction`.
