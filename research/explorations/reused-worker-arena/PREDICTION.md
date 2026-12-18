# Frozen before measuring: reused-worker-arena (VM stage)

Committed before any timed run (claim rule R2). Smoke runs of 2 calls on a 16 MB text
corpus, used only to check that every arm runs, are the only executions before this commit.

## Question

Is the cost of writing decoded output into fresh memory (the page fault, the kernel's zero
fill, the read for ownership) what limits worker scaling, so that a worker decoding every
block into one reused, pre-touched arena removes it? On this VM, at 1, 2 and 4 workers; the
claim's 7-10 worker question is the i9's (rule R6), below.

## Contract

- Code: `src/main.rs` at this commit, on `mibz2` at its parent commit (master `c3e05c85`
  plus nothing in `src/`). Driver arms use the pool workers' kernels (`bwt::OpenCells`
  through the public `decode_block`), block boundaries from `mibz2::scan` on the calling
  thread (serial, charged in each call; reported as `scan_ms`).
- Arms: `arena` (one reused arena a worker, kept across calls), `arena4` (four, rotated),
  `fresh` (a new mapping for every block's output: the only difference from `arena`), `cold`
  (worker state made anew each call), and the shipped routes `par` (`decode_parallel`),
  `into-reuse` (#3653's reused, pre-touched whole-output buffer through
  `try_decode_into`), `into-fresh` (the same into a fresh calloc'd buffer per call),
  `pooled` (`decode_pooled_into`, a counting sink).
- Corpora: Wikidata ×4 (`wikidata.bz2`, SHA-256 `82f65ace…`, rebuilt from the `bench-data`
  windows because the dump is no longer served, four times; `wikidata_x4.bz2` SHA-256
  `0b820d14…`) and text ×4 (`ab gen` scale 8 `text.bz2` four times, 19,060,420 bytes,
  SHA-256 `e76b8ee4…`, the size #3653 used).
- Builds: default release and 32-byte branch-aligned
  (`RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'`).
- Timing: `run_bench.py`, 3 rounds; in each round, each build, corpus and thread count runs
  every arm once in a rotated order, each in a fresh process of 4 calls (call 0 cold, 1-3
  repeat). Statistic: per (arm, build, corpus, threads), the median over rounds of the
  median of the repeat calls; ratios are taken within a round, then the median over rounds.
- Measures per call: wall, user and system CPU (getrusage, whole process), minor faults,
  bytes; `decode wall` = wall minus `scan_ms` for driver arms.
- Exactness: each arm's whole output against `bzip2 -dc` (libbzip2) on both corpora at 1
  and 4 threads; the malformed suite (`malformed`: 10 truncations, 40 bit flips, stored-CRC
  corruption of every eighth block) against `mibz2::decode`'s error kind and block index.
- Instructions: Cachegrind `Ir` per output byte of `arena` and `fresh`, 1 thread, 1 call,
  Wikidata ×1 (user space only: Cachegrind does not see the kernel's fault and zeroing).

## Decision rule (frozen)

- **Kill early** (the claim's VM rule) if `arena` is slower than `fresh` by more than 8.5%
  in decode wall at 1 or 4 workers on either corpus in either build, or if any arena arm is
  not exact.
- **Screen passes** (queue the i9 recipe, R6) otherwise. The VM ratio is reported; it does
  not decide the claim, whose rule is wall at 7-10 workers on the i9 by at least 8.5%.
- `arena4` against `arena`, and `cold` against `arena`: reported; a difference under 8.5% is
  not a difference.
- No reruns to change a verdict. A run that fails for an environmental reason (out of disk,
  killed) is repeated whole and the failure recorded.

## Prediction (VM)

Projection inputs: #3653's VM figures (`B0_baseline_par` repeat system time 185.9 ms against
`O_slice_4k` 21.5 ms for Wikidata ×1, so fresh output costs about 0.78 ms of kernel CPU per
MB), and a page fault per 4 KiB of fresh output.

| measure (repeat call) | `arena` | `fresh` | `cold` | `par` | `into-reuse` |
|---|---|---|---|---|---|
| minor faults, Wikidata ×4 (838.8 MB) | < 1,000 | ≈ 205,000 (one per page) | ≈ 900 × threads | ≈ 230,000 | ≈ 5,000-25,000 (worker scratch) |
| system CPU, Wikidata ×4 | < 30 ms | ≈ 650 ms | < 40 ms | ≈ 750 ms | < 120 ms |

- `fresh` / `arena` CPU (user + system): 1.08-1.15 on Wikidata ×4, at every worker count;
  user CPU equal within 3% (a page the kernel has just zeroed is in cache when the worker
  writes it).
- `fresh` / `arena` decode wall: Wikidata ×4 1.08-1.14 at 1 worker, 1.08-1.20 at 4 (faults
  in one address space contend on its locks); text ×4 1.03-1.08 at both (decoding text costs
  about twice as much per output byte, so the same fault cost is half the share).
- `arena4` / `arena`: 0.97-1.03 (the VM's 2 MiB L2 and 504 MiB L3 hold four arenas a worker;
  the B6 effect needs the i9's 20 MiB L3).
- `cold` / `arena`: 0.99-1.02 (a few MB of fresh scratch a call).
- `into-reuse` / `par`: 0.70-0.85 on Wikidata at 4 workers (#3653: 0.72-0.77 on ×1).

What the projectors cannot see, and how each is checked: the kernel's fault and zero-fill CPU
(not in a log: measured here as system time and faults); contention on the address space's
locks as workers fault together (measured: the `fresh` ratio's change from 1 to 4 workers);
emission order and register pressure (unchanged: the same kernel, the same calls; only where
`out` points differs); exactness of the deliverable (checked against libbzip2 and the
malformed suite).

## Projection carried for the i9 (not re-run)

The claim asks for the #3661 c1 / Neon B6 projection re-run at the claim's pin. It is not
re-run here: it needs the staged Lackey whole-worker logs of blocks 81-99 (100-140 MB each,
recorded at `9a5bb2f5`, not committed), and the VM stage does not decide on it. The frozen i9
figures are therefore #3661's (results/fresh-vs-reuse-raw.txt) and Neon B6's, at
`9a5bb2f5`:

| workers (one log a core) | DRAM fills over all cores, fresh → reuse (lines) | bytes of DRAM traffic per output byte |
|---|---|---|
| 1 | 58,259 → 28,202 | — |
| 4 | 232,057 → 111,876 | — |
| 7 | 442,050 → 203,647 | 1.86 → 0.07 |
| 10 | 787,674 → 409,074 | 3.36 → 0.89 |

and B6: four rotated buffers a worker against one, at 10 workers, walk DRAM fills 14,008 →
1,066 lines a block and walk memory time -8.1% (provisional, below the 8.5% resolution).
Expected on the i9 (the claim's rule): `arena` beats the fresh destination in wall by more
than 8.5% at 7 and at 10 workers; the cliff (aggregate throughput falling past 6-7 workers)
moves right or flattens under `arena`, and does not under `fresh`.

## Amendment 1 (written during the first VM run, before any `fresh-keep` measurement)

Written after seeing round 0's rows at 1 and 2 workers (the `fresh` arm already measures
1.17-1.22 times `arena`'s wall at 1 worker on Wikidata ×4), and before the 4-worker rows.

A flaw in `fresh` as frozen: it unmaps each block's buffer as soon as the block is decoded,
while the other workers run in the same address space. Each unmap then needs a TLB shootdown
on every CPU running a worker, a cost a whole-output destination (freed once, after the
workers) does not pay. So at more than one worker `fresh` overstates what fresh output costs.
The frozen `fresh` arm and its rule stay as they are. Added, as a distinct arm measured after
this commit: **`fresh-keep`**, the same fresh mapping for every block, kept until every worker
has finished and then all freed inside the call.

- Prediction: minor faults as `fresh` (one a page); system CPU 0.5-0.8 ms per MB, below
  `fresh`'s at 4 workers; `fresh-keep` / `arena` decode wall 1.08-1.20 on Wikidata ×4 at 1, 2
  and 4 workers, 1.03-1.10 on text ×4.
- Rule: the frozen early-kill rule applies to `fresh-keep` exactly as to `fresh` (kill if
  `arena` is slower than `fresh-keep` by more than 8.5% at 1 or 4 workers); the i9 recipe's
  fresh comparator becomes `fresh-keep`, with `fresh` kept beside it.
- Timing: `run_bench.py --arms arena,fresh-keep,fresh`, the same 3 rounds, builds, corpora
  and thread counts, in a separate file (`results/vm-timing-amend1.jsonl`).
