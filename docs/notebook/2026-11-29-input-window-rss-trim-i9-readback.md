# input-window-rss-trim: i9 C6 readback (STOP) and the cause of the one failing cell

Date: 2026-11-29
Claim: `input-window-rss-trim` (now `dropped`), successor `input-window-rss-trim-rescue` (idea).
Registration: `docs/journal/2026-11-29-input-window-rss-trim/registration.md` (copied from PR #1660's branch at `523525ab`; byte-identical to the bundle's `registration.md`).
Gates 1-2: `docs/notebook/2026-11-29-input-window-rss-trim-gates-1-2.md` (copied likewise).

## The bundle

- `origin/evidence` `17dbd42c`, `input-window-rss-trim/run-20261129T212504Z.tar.gz`. sha256 `e45a37fc34ce05cb8db9670b6e8c348911d40192d820d0f5557978a1e9f5fb3e`, recomputed, matching the `.sha256` file and the commit message.
- `provenance.json`: head `523525ab02e7ec451663ade8a2bbb7eedf2f0416`, base `8904c6a975ea277feaafdbc34109408e7a56fb41`, 16 rounds, settle 2 s, not smoke. The checkout was shallow (`ancestry_checked: null`), which §1 of the registration allows.
- `identity.json`: an exact 4-file decoder diff, constants checked both sides, and distinct binaries.
- `host.json`: 10C/20T, all 20 CPUs allowed, `require_i9`.
- §2 VOID checks: all 36 parity cells match libbzip2. There are 576 timed rows with no `err`.
- Rescoring: running `bench/input_window_rss_trim.py score` from the PR head on a copy of the bundle reproduces `outcome.txt` exactly.

## The verdict: STOP

`STOP: clause 4b: pattern/8 wall 95% CI lower 1.0690 > 1.020; clause 5: pattern/8 secondary wall ratio 1.0912 > 1.050`

| cell | role | wall (cand/base) [95%] | peak RSS (median ratio) |
|---|---|--:|--:|
| wikidata/1 (workers-lazy) | primary | 0.9958 [0.9933, 0.9984] | 0.491 (32.3 -> 15.9 MiB) |
| wikidata/1-seq | primary | 0.9918 [0.9837, 1.0000] | 0.737 (30.0 -> 22.1 MiB) |
| wikidata/6 | primary | 0.9912 [0.9830, 0.9993] | 0.608 (55.1 -> 33.5 MiB) |
| wikidata/8 | primary | 0.9824 [0.9685, 0.9965] | 0.669 (61.5 -> 41.1 MiB) |
| wikidata/10 | primary | 0.9823 [0.9721, 0.9926] | 0.655 |
| wikidata/12 | primary | 0.9912 [0.9803, 1.0021] | 0.670 |
| text/1, text/8 | primary | 1.0049 [0.986, 1.024]; 0.8969 [0.881, 0.914] | 0.967; 0.894 |
| records, random, runs, onebyte (1W, 8W) | secondary | 0.901-0.992, every interval below 1 | 0.72-0.99 |
| pattern/1 | secondary | 0.9978 [0.9780, 1.0179] | 1.000 |
| **pattern/8** | secondary | **1.0912 [1.0690, 1.1138]** | 0.999 |

Clauses 1 (1W <= 0.550), 2 (8W <= 0.750), 3 (no RSS above 1.050) and 4a (no primary cell slower beyond noise) pass. Clauses 4b and 5 fail on `pattern/8` alone. It is not a RERUN, because RERUN applies only when 4a alone fails. Under §5 of the registration: #1660 closes unmerged, its branch and ready tag stay, and a scoped dead-end row records the STOP. C2 is untouched.

pattern/8 diagnostics from `runs.jsonl` (medians, base -> candidate): wall 15.8 -> 17.3 ms, CPU 97.9 -> 101.7 ms, instructions 3.62e8 -> 3.77e8, voluntary context switches 40.5 -> 65. RSS is flat. text/8 also moved from 47 to 100 switches, but it got faster.

## The cause (found after the data, on the VM; diagnostic, it gates nothing)

`pattern` is 1.1 kB of bz2 that decodes to 19.6 MB. The whole input fits in one chunk at either size, so the constants cannot cost it anything on the input path itself. The cost comes from glibc. Both `ab` builds ran on a 4-vCPU VM at 4 threads, `pattern` from `ab gen 4`, with getrusage over 15-21 alternating rounds and `strace -c` / `strace -e munmap` on single runs:

| arm, allocator | mmap / munmap per decode | voluntary ctxsw (median) |
|---|--:|--:|
| base, default glibc | 41 / 16 | 36-37 |
| candidate, default glibc | 67 / 42 | 83-91 |
| base, `MALLOC_MMAP_THRESHOLD_=4194304` | 41 / 19 | 39-41 |
| candidate, `MALLOC_MMAP_THRESHOLD_=4194304` | 39 / 15 | 33-35 |
| both, `MALLOC_MMAP_THRESHOLD_=131072` | | 80-93 |

The munmap sizes unique to the candidate are 12 × 1,802,240 B (the scanner's `syms`), 9 × 958,464 B (block output) and 4 × 3,600,384 B (`tt`). The base frees one mmapped 4 MiB input chunk early. glibc's dynamic threshold then rises to that chunk's size, so every later per-block buffer is recycled inside the heap. The candidate's 512 KiB chunks raise the threshold only that far, so the per-block buffers above it are mmapped and unmapped once per block. Each munmap is a TLB shootdown across the process's threads, which fits a cost that appears at 8W and not at 1W, and is largest where a block's decode is cheapest. `text` shows the same doubling of context switches. VM wall times are too noisy to separate the arms (intervals of about ±10%).

So the base's freedom from this churn was a side effect of its input buffer's size, not a property of the decoder. On macOS's fixed thresholds it pays the churn already, which is the case `allocator-fixed-threshold-buffers` (#1594) addresses for `syms`.

## Next

`input-window-rss-trim-rescue` keeps #1660's constants and recycles the per-block buffers at their source, so that no threshold matters. It is registered anew, with an mmap-count diagnostic clause and a C6 review. `523525ab` is never re-run as it stands.
