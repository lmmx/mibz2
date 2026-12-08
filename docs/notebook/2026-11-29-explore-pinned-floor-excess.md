# Explore: pinned i9 wall as floor × excess, and what it leaves for a 5T rescue

Summary: on i9 Wikidata x4, pinned walls are 1.05–1.09× the cell's own CPU floor when trimmed, and 1.10–1.20× when every CPU runs a worker. #1282's 7T gain was the kernel, its 9T gain was packing, and no worker count at 5T beats the trim. Lowering the workers' priority recovers nothing on a 3-vCPU VM.

29 November 2026, claim `explore`. Sources: the returned #1282 bundle (`origin/evidence` `0f71cb1d`, `plan-schedule/run-20261129T140735Z`, sha256 `7b01f66c…`, wikidata x4, 12 rounds, base `7ee1731b` vs head `c406fee6`), the v0.5.20 crossover bundle (`378827fc`, `crossover/run-20261129T174602Z`, sha256 `dd7a770b…` recomputed, at `6fe898c9`), and a 4-vCPU VM probe. Script and VM rows are in [`docs/journal/2026-11-29-explore-pinned-floor-excess/`](../journal/2026-11-29-explore-pinned-floor-excess/).

## The decomposition

For a run pinned to `t` CPUs, take the **floor** to be `max(W/nw, cpu/t, S)`: `W` is the workers' summed CPU, `nw` the worker count, `cpu` the whole process's CPU, `S` the scanner's. The floor is the shortest wall the run's own CPU demand allows on its CPUs. **Excess** is `wall / floor`. With `nw = t` the floor is `cpu/t`, because the scanner, reader and main thread share the workers' CPUs. Comparing `wall` with `W/nw` alone, as I first did, overstates the cost of `nw = t` by that packing term (about `1.35×` on the VM, mostly arithmetic).

The #1282 bundle on Wikidata x4, by pinned `t`, median of 12 rounds (`floor_excess.py runs.jsonl wikidata`):

| t | base nw (kernel) | base wall | base excess | head nw | head wall | head excess |
|--:|---|--:|--:|--:|--:|--:|
| 4 | 3 eager | 0.4719 | 1.050 | 3 | 0.4768 | 1.047 |
| 5 | **5 eager** | 0.4180 | **1.097** | 4 lazy | 0.3601 | 1.063 |
| 6 | 5 lazy | 0.2908 | 1.064 | 5 | 0.2907 | 1.066 |
| 7 | **7 eager** | 0.3765 | **1.133** | 6 lazy | 0.2529 | 1.073 |
| 8 | 6 lazy | 0.2393 | 1.082 | 6 | 0.2388 | 1.084 |
| 9 | **9 lazy** | 0.2302 | **1.200** | 7 lazy | 0.2097 | 1.091 |
| 10 | 7 lazy | 0.2087 | 1.088 | 7 | 0.2084 | 1.090 |

- **Trimmed cells (`nw <= t - 1`):** excess 1.047–1.091, rising slowly with `t`. This is the lifecycle tail and imbalance, about 17–30 ms.
- **`nw = t` cells:** 1.097, 1.133 and 1.200 at 5, 7 and 9 threads. The cost of oversubscription grows with `t`: +3.2%, +5.6% and +10.0% over the trimmed cell at the same `t`.

## What #1282's gains were made of (derived from the table)

Head over base is the product of a floor ratio and an excess ratio:
- **7T** (0.672): floor 0.709 × excess 0.947. Almost all of it is the kernel (eager to lazy), not the worker count.
- **9T** (0.911): floor 1.000 × excess 0.909. All of it is packing; both arms are lazy.
- **5T** (0.861): floor 0.883 × excess 0.969.

## Consequence for `pinned-trim-cliffs-rescue`'s 5T clause

That claim lets 5T return only with a distinct mechanism, such as another worker count or window. The table prices the count option:
- **5 lazy at 5T:** floor `cpu/5 ≈ 1.64/5 = 0.328 s`, only 2.8% under 4 lazy's `W/4 = 0.3375`. At the measured `nw = t` excess for 5T (1.097, an eager cell, so an assumption for lazy) the prediction is about 0.360 s, which is the trim's own wall. That is about 0.86× of base, not ≤ 0.85.
- **What clears 0.85 (0.3553 s):**
  - At the trim's 1.063 excess: a worker-CPU cut of ≥ 1.3% (`W ≤ 1.332`).
  - With 5 workers: an `nw = t` excess no worse than 1.083.
- **Ceiling:** perfect packing would give 0.785×.

So a plan-only change at 5T has no visible room past the trim. The bar falls to a cheaper worker, or to a way of running `nw = t` without its excess. Window size is untested here.

## Is the `nw = t` excess scheduling priority? (VM, null)

`taskset -c 0-2` (3 vCPUs, Xeon @ 2.10GHz), `ab --arms mibz2-workers-lazy --threads 2,3`, wikidata x2, 10 rounds a block, in the order A1, B, A2 (`B` with every `mibz2-<n>` worker reniced to +10 by a watcher on CPU 3; checked live: workers 10, scanner and reader 0). All 60 hashes are equal.

| block | nw = 2 wall / excess | nw = 3 wall / excess |
|---|--:|--:|
| A1 | 0.4962 / 1.101 | 0.4076 / 1.106 |
| B (workers nice 10) | 0.5035 / 1.102 | 0.4190 / 1.043 |
| A2 | 0.5071 / 1.075 | 0.4172 / 1.062 |

- **No measurable `nw = t` excess at `t = 3`** (1.106 and 1.062 against 1.101 and 1.075). That agrees with the i9's trend of excess growing with `t`, but it makes this a weak test of priority.
- **Lowering the workers' priority did not lower the wall** (0.419 s against 0.408 and 0.417 s). Unchanged-order drift between A1 and A2 is about 2%.
- **Not a test of the i9's 9T excess,** which would need `t ≥ 7`.

## Replication and caveats

- **The v0.5.20 crossover (wikidata x1, 60 ms walls) does not separate `nw = t`.** Excess is 1.09–1.36 throughout, and at 4T the untrimmed arm is lower, 1.089 against 1.181. At 1/4 of the bytes, fixed lifecycle cost (~16 ms, `parallel-decoder-pool-and-sysfs-cache`) and the 10 ms resolution of `thread_cpu` swamp the term. The x4 table is the evidence; x1 neither confirms nor contradicts it.
- **The cliffs themselves persist at v0.5.20:** pinned 7T 0.103 s / 131 MB and 5T 0.116 s / 101 MB, against 6T 0.078 s / 40 MB. These are v0.5.15's numbers, so the rescue's premise still holds.
- **Derived, not measured:** the floor uses process CPU, so CPU spent spinning or waiting inside the process would sit inside "demand". The 5T prediction for 5 lazy workers borrows an eager cell's excess.
