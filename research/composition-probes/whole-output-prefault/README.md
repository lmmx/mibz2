# whole-output-prefault: decode_parallel's serial append is on the critical path; a first-touch helper takes back about a third of it (VM, ROOM)

Claim `decoder-composition--whole-output-prefault`; registration frozen at b96a77f4
([registration.md](registration.md)) before any measured comparison; follow-up 2 of
#2752 (`research/composition-probes/output-write-allocate/`).

## Question

`decode_parallel`, and so Python `mibz2.decompress` at threads > 1, appends every block with
`extend_from_slice` on the reader thread into one fresh `Vec`. Every output page is a
first-touch fault and a kernel zero fill on that one thread. Is that on the critical path,
and does a helper thread that first-touches the output ahead of the append cut wall without
raising CPU or peak memory beyond a frozen bound?

## Result (frozen rule: ROOM, VM evidence only)

Wikidata x4 (838.8 MB out), 4 threads, 15 fresh-process rounds, order rotated:

| arm | wall median | paired ratio vs a0 | rounds < 1 | CPU ratio | VmHWM |
|---|---:|---:|---:|---:|---:|
| a0, shipped `decode_parallel` | 819.1 ms | | | | 963.3 MiB |
| p8x2, epoch-sized + first-touch helper | 792.5 ms | **0.931** (0.791..1.033) | 11/15 | 0.984 | +25.3 MiB |
| o8x2, exact size (diagnostic) | 786.4 ms | 0.956 | 13/15 | 0.989 | +1.7 MiB |
| d, drain only (diagnostic) | 643.1 ms | 0.778 | 15/15 | 0.830 | 169.1 MiB |

Guards (10 rounds each, bound 1.02): Wikidata x4 at 2 threads 0.984; text x4 (256 MiB out)
1.008; random x2 (64 MiB out) 0.988. CPU 0.99-1.01 and VmHWM +24..+30 MiB on each.

Every run's output length and CRC-32 matched the pins (0 mismatches over 100 runs).

## What it means

- **The append is on the critical path.** Taking the whole output away (d) removes 22% of
  wall and 17% of CPU at four threads on this VM. Assembly is not overlapped by the workers;
  the reader thread is the bottleneck while it faults.
- **First-touch off the reader recovers about a third of that gap** (0.931 against the 0.778
  ceiling), at equal CPU. The faults still happen, on another thread, so total work is the
  same; what changes is that they no longer serialise behind the reader's copies.
- **Sizing is not the cost.** Exact sizing (o8x2) is no better than doubling epochs
  (p8x2): glibc grows the reservation by mremap, as the 27 November Vec-growth audit
  found (dead-ends row 50).
- **What is left** (0.931 to 0.778) is the reader's copy itself (838.8 MB through the cache)
  plus the remaining fault cost the helper does not hide on four vCPUs, where it competes with
  four workers, the feeder and the reader. The calibration's non-temporal copy (#2752: halves
  a prefaulted copy) is the next lever for the copy half.

## Caveats

- One VM (4-vCPU Xeon @ 2.10 GHz, 260 MiB L3, Linux 6.18.44, THP `madvise`); VM fault costs
  are inflated (#2752), so the i9 split is **unknown**. The margin on the round count is
  exactly at the bar (11/15).
- Peak RSS rises by up to (lookahead + 1) pieces = 24 MiB, touched ahead of the reader; it
  is returned by `shrink_to_fit` at the end.
- The candidate needs one `unsafe` line (`Vec::set_len` after `write_copy_of_slice` filled the
  prefix). Production use is new unsafe code under B5.
- Python `decompress` then copies the whole output again into `PyBytes`
  (owner decision `python-zero-extra-copy`); this lever is independent of that.

## Files

- `src/main.rs`: arms a0, p, o, d (`#![deny(unsafe_code)]`, one allowed `set_len`). `cargo fmt` was applied after the runs and one clippy lifetime elision (layout and signature only; the measured code is b96a77f4).
- `run.sh`: fresh process per arm per round, rotated order. `summarise.py`: the rule's figures.
- `gen-corpora.sh`: the text and random guard corpora (from the repository at 8bb59f60).
- `data/`: raw per-run TSVs, `summary.tsv`, `env.txt`, `corpora.sha256`, `SHA256SUMS`.
