# Synthesis, pass 41: #1660's pattern/8 loss is the allocator after all

Deltas read since pass 40 (`245b77d6`): `allocator-fixed-threshold-buffers` and its `-integrate`, `incident-review-2bca59-2c15ce`, `input-window-rss-trim-i9-stop`, `take-review-closing-card-2`, `workstation-prototype-supply`, `rle1-2load-split-arms`; notebooks `input-window-rss-trim-i9-readback`, `input-window-rss-trim-gates-1-2`, `allocator-syms-end-peek/`.

## The relation: two accounts of one cell disagreed

Pass 40 (`2026-11-29-synthesis-fortieth-pass.md` §2) tested "glibc's dynamic mmap threshold causes #1660's `pattern/8` loss" and called it **REFUTED**: head made 2.2× base's mappings (its rule wanted ≥ 5×) and, with the threshold fixed at 32 MiB, wall stayed at 1.077 [0.980, 1.184]. It named `ChannelSource::view` and `LOOKAHEAD` as the remaining suspects. The i9 readback, written later, located the cause in that same threshold (per-block `syms`, block output and `tt` mmapped and unmapped once a block) but measured no wall. The rescue card `input-window-rss-trim-rescue` follows the readback. Both cannot steer the rescue.

Read cold, pass 40's own table already leaned the other way: its CPU ratio fell from 1.113 to 1.006 under the fixed threshold. Its refutation rested on an arbitrary 5× count bar and on a 4-thread wall whose interval was ±10%. The i9 cell is at **8** workers.

## The discriminating run (rule written before data: `rule.txt`)

Base `8904c6a9` and head `523525ab` built separately (`cargo build --release --example ab`, rustc 1.99.1, separate target dirs, binaries differ), `pattern.bz2` from `ab gen 4` (1,116 B), `ab child mibz2 T`, 4-vCPU VM, shuffled rounds, getrusage via `wait4`, bootstrap 95% intervals on the ratio of medians (`harness.py`; rows `rows_4.json` sha256 `4feae63c…`, `rows_8.json` `0d113cb3…`).

| T | env | wall head/base | CPU head/base | vol. ctxsw base → head |
|--:|---|--:|--:|--:|
| 4 | default | 0.995 [0.985, 1.023] | **1.049 [1.015, 1.115]** | 39.5 → 85.5 |
| 4 | `MALLOC_MMAP_THRESHOLD_=4194304` | 0.999 [0.987, 1.021] | 0.986 [0.950, 1.023] | 40.5 → 39 |
| 8 | default | **1.142 [1.093, 1.206]** | 1.024 [0.959, 1.104] | 74 → 149.5 |
| 8 | `MALLOC_MMAP_THRESHOLD_=4194304` | 0.912 [0.836, 1.102] | 1.006 [0.922, 1.063] | 66.5 → 66 |

**SUPPORTED** under the frozen rule (default CPU lower bound > 1; pinned interval contains 1). At 8 threads the VM reproduces the i9's direction and size (+14% here, +9.1% on the i9) and pinning the threshold removes it, along with the doubled context switches. Minor faults are flat in every cell, so the cost is the munmap/mmap traffic (TLB shootdowns and the threads waiting on them), not refaulting. Pass 40's REFUTED was wrong on this evidence; its two alternative suspects are not needed to explain the cell.

## What follows

1. **The rescue's mechanism is right.** Pooling the per-block buffers at source should clear `pattern/8` under any threshold. Its registration can make "pattern 8T wall with and without a pinned 4 MiB threshold" a diagnostic clause: equal within noise means the churn is gone.
2. **Master already pays this on fixed-threshold allocators** (the macOS wheels' regime, and musl). Base under `MALLOC_MMAP_THRESHOLD_=131072` (`h2.py`): `pattern` 4T CPU **1.123 [1.078, 1.161]** and ctxsw 40 → 95.5 against default glibc; `text` 4T wall 0.952 [0.928, 0.981], CPU 0.981 [0.952, 1.037], ctxsw 40 → 88.5. 1T is neutral on both. So the churn costs CPU where blocks are cheap and is hidden where they are not. #1594 removed one source (`syms` at a stream's end); the rescue removes the rest, and is therefore also a gain for shipped macOS wheels on cheap-block inputs, not only a repair for #1660. A fixed-128 KiB arm in its registration would measure both at once.

## Caveats

VM, not the i9; 26–45 ms runs; 8T oversubscribes 4 vCPUs (the i9 does not), which may exaggerate the shootdown cost. One corpus for the head/base question. Nothing here relaxes #1660's STOP (C2).
