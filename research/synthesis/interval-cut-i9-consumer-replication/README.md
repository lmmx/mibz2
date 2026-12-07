# i9 replication of the interval-cut emitter consumer screen

- **Investigation:** `grothendieckian-synthesis--interval-cut-i9-consumer-replication`
- **Mechanism:** `interval-cut-consumer-i9-screen`
- **Draws on:** `interval-cut-residual-builder` (idea claim; step 1 of its stop test) and
  `research/synthesis/interval-cut-emitter-consumer/` (#2616).
- **Base:** `origin/master` `f842fa96a5`, which contains #2616's hook and harness unchanged.
- **Recipe:** `just bench-interval-cut-i9` (`physical.sh` → `physical.py run`), one bundle back.
- **Purpose:** `mechanism`. Diagnostic only: no production change, adoption, release gate or
  decoder claim.

---

## Frozen registration (written before any i9 data)

### 1. Question

#2616's development screen found that the shipped four-lane walk consumes the residual table of
the census-chosen cut `fixed:GF:1:4` faster than Open's own table: B faster in 7 of 9 pairs,
exactly the threshold, with g = 12.35 ms summed worker walk (53 µs per block), on a 4-vCPU
development host at 8 threads, oversubscribed. Does that saving hold on the pinned i9 at the
standard unpinned 10-thread cell, under the same harness and the same decision quantity? Only if
it holds does the idea claim `interval-cut-residual-builder` earn its builder probe, priced
against this run's $C_0 + g$.

### 2. What is measured (unchanged from #2616)

The harness is `research/synthesis/interval-cut-emitter-consumer/harness/`, built at the run's
pin with `cargo build --locked --release` under toolchain 1.99.1. Nothing in it is changed. One
arm per process:

- **A (`open`)**: Record Open's own tables, then Replay construction only.
- **B (`residual`)**: identical, except that the Record pass stores the residual Open-format
  table of `fixed:GF:1:4` (#2616 README section 2) via `construction::set_substitute`.

Each process first runs an untimed hashed Record pass and an untimed hashed Replay pass. Both
must reproduce the reference output SHA-256 (the harness asserts it and exits non-zero
otherwise). It then runs `REPS` timed Replay passes into a sink and prints one JSON row per pass:
`wall_ns`, summed worker `replay_walk_ns`, `replay_edge_copy_ns`, `replay_lanes`,
`replay_fallback`, `substituted`, `record_admitted`, `record_construct_admitted_ns` and the
check pass's lanes and fallbacks.

### 3. Cell and schedule (frozen)

- **Corpus:** the pinned single `wikidata.bz2` (`bench/wikidata.json`), SHA-256
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 bytes, as in
  #2616. Reference output (C libbzip2, computed at run time) must be 209,700,196 bytes with
  SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`.
- **Threads:** 10 requested, unpinned (no `taskset`), the standard i9 diagnostic cell.
- **Pairs:** 16, in fixed alternating order: pair *i* runs A then B when *i* is even, B then A
  when *i* is odd. One fresh process per arm per pair; no settle between processes.
- **Reps:** 5 timed passes per process. A process's $E$ is the `replay_walk_ns` of its median
  pass (third of five by `replay_walk_ns`), as #2616's scorer.
- **Caps:** 120 s per process (timeout kills the process group and voids the run); 900 s of
  summed process wall time for the whole measurement, or the run is void.
- **Recorded beside the data, not used by the rule:** host (`lscpu`, `uname -a`), toolchain,
  harness binary SHA-256, pin, package temperature before each process where readable, and
  per-process rusage.

### 4. Validity (any failure: INVALID, no verdict)

1. Corpus SHA-256 and reference output size and SHA-256 equal section 3's.
2. Every process exits 0 within its timeout and prints exactly 5 rows with `threads = 10`.
3. Every row has `replay_fallback = 0` and `check_replay_fallback = 0`.
4. Every row in both arms reports the same `replay_lanes` $L$, with $L \ge 200$ (the development
   host had 233), and `record_admitted = L`. Otherwise the i9 routes this corpus differently at
   10 threads, and the cell is not the one registered.
5. Every `open` row has `substituted = 0`; every `residual` row has `substituted ≥ L − 2`
   (#2616: 232 of 233).
6. Summed process wall time within the 900 s cap.

### 5. Decision rule (frozen)

Let $d_i = E_{A,i} - E_{B,i}$ for pairs $i = 0..15$, $g = \operatorname{median}(d_i)$ and
$w = \#\{i : d_i > 0\}$.

- **HOLDS (BUDGET g on i9):** $w \ge 12$ of 16 and $g > 0$. The residual table's emission
  saving replicates on the i9. $g$ in total and per block ($g/L$) is the consumer budget for the
  builder probe of `interval-cut-residual-builder`.
- **NO BUDGET:** otherwise. The development screen's saving does not replicate on the i9 cell;
  the interval form receives no construction budget from emission, and the idea claim's stop
  test fires at step 1.

The threshold 12 of 16 (one-sided sign test p ≈ 0.038) is stricter than #2616's 7 of 9
(p ≈ 0.090), because the development result sat exactly on its threshold.

### 6. Reported alongside (diagnostic, outside the rule)

- Median $E$ per arm, in total and per block; median paired wall difference; median edge-copy
  time per arm (a replay artefact a real constructor would not pay; not in $g$).
- $C_0$ on the i9: the median over `open` processes of `record_construct_admitted_ns / L`, Open's
  own construction per block timed during Record. The builder probe's budget per block is
  $C_0 + g/L$ on this cell.
- The sign-test p-value of $w$.

### 7. Budget

About 2 minutes of measurement (32 processes of about 2 s) and a few minutes of build and corpus
materialisation; queue estimate 10 minutes. One attempt. A NO BUDGET or INVALID result is
recorded and is never re-run to chase a different verdict; a changed cell is a new registration.

### Pre-registration checks on a VM (not evidence)

Before this registration was frozen, the harness was built `--locked` at `f842fa96a5` on a
4-vCPU VM and each arm run once at 10 threads with 2 reps, only to confirm the route and
exactness: 233 Open-route blocks, 232 substituted, 0 fallbacks, both reference hashes
reproduced, about 1 to 2 s per process. These timings are not data for this rule.

---

<!-- RESULTS BELOW (after the bundle returns) -->

## Disposition: withdrawn before any run (duplicate)

Not run. The same replication had been claimed 43 s earlier under another name, `grothendieckian-synthesis--interval-cut-consumer-i9` (research/synthesis/interval-cut-consumer-i9/, #2644). It ran on the i9 before this recipe was queued and returned **VALID REPLICATES**. On Wikidata x4 at 10 threads unpinned, the residual table was faster in 9 of 9 pairs, with g = 151.2 µs per block and C0 = 660.9 µs per block, which gives the builder a budget of 812.1 µs per block. The stricter 12-of-16 rule here could not change that licence, so a second i9 run is not worth the machine time. The `ready/bench-interval-cut-i9` tag was cleared and its queue row was never added (#2673 closed unmerged). The recipe stays in the tree as a frozen, unrun registration. A deliberate future repeat would need its own delta saying why. Incident `2026-12-07T020500Z-109b87`.
