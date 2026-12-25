# Work as the stream decoder does while blocks walk

**Withdrawn before any i9 data, 24 December 2026.** It reacts to blocks that have already walked and still sends text through the pool, and its review found it not fit to queue (6498460151). `../predict/` replaces it.
The recipe is at 33bf73d0; the code stays behind the feature. The rest of this page is as it was registered.

Same investigation, `decoder-composition--stream-source-pool`. Code: `src/pooled/gate.rs`, feature `stream-pool`, off by default, safe Rust.
The second i9 run (`../gate/README.md`; `frontier/deltas/2026-12-24-stream-pool-gate-readback.md`) gave NONE. Capping the back halves at six took text at 10 unrestricted
threads from 1.448 to 1.178 of `BzReader::parallel`'s time, and its CPU from 2.448 to 1.540. That is not enough.

## What the cap left

`BzReader::parallel` runs text on one scanner and six workers: six sets of tables and buffers, about 5 MB each, on a 20 MB L3. The capped pool also inverts six blocks
at a time, but the permits pass among ten threads and each thread keeps its own set, so ten sets go through the cache. The four threads without a permit read symbols
ahead. And until three blocks have finished, nothing is held: the first ten blocks of the file's 56 run at once. These are inferences from the code; which of them costs what is
measured here.

## The change

While blocks walk (three of the last four large ones), three things, each its own switch (`Hold`):

- `t`: the blocks share as many sets of buffers as may run at once, the last used first;
- `f`: one thread at a time reads symbols, and the thread that delivers blocks no longer decodes. So C + 1 threads work, as in the stream decoder. Blocks go
  through both halves in the input's order;
- `s`: blocks are held from the first one, until two of the last four have not walked.

On the 4-CPU VM (260 MB L3, so no cliff to repair) peak memory falls with them: text x8 from 115 to 74 MB at 10 threads, where `BzReader::parallel` takes 117, and `pattern` from 111 to 61.
The VM cannot say whether the time follows. With eight threads and C = 4 on its 4 CPUs the three together take 0.93, 0.86 and 0.94 of the plain cap's time on text, `pattern` and random.

**Tried and dropped:** handing the rest of the input to the stream decoder itself at the first block not begun. It is exact, but the pool drains before
the stream decoder fills, and that cost 10 to 17% on text and `pattern` on the VM.

## i9 registration (frozen before any i9 data)

`bench-stream-pool-shape-i9`: `run.sh`, `i9.py`, `validate.py`, with the earlier runs' inputs, builds, order and timing: one decode a process, 12 rounds and a dropped
warm-up, 1.5 s settle. About 30 minutes. Every arm's output is compared on every input first.

- **Arm judged:** the pool with C = 6 and `t`, `s` and `f`, on as many threads as asked, ten at 20. C is not chosen here. **Baseline:** `BzReader::parallel`, same file, threads and binary.
- **Placements:** 10 unrestricted (both builds; zeros too), 10 pinned, 8 and 20 unrestricted. 6 pinned and 4 are left out: their gain on distinct blocks was 4%.
- **Rule at a placement**, unchanged from `../gate/README.md`: Wikidata x4 and distinct both have an upper bound of at most 0.95 (in both builds at 10 unrestricted); no guard's ratio is above 1.05; text is not slower beyond
  noise, or the better primary's conservative gain is at least three times its loss. The primaries are timed with the arm judged, so blocks of theirs that are held count in their times and need no refusal.
- **Outcome:** `ADMIT` with the placements that pass, or `NONE`. ADMIT justifies registering the change to `BzReader::parallel`'s dispatch on the release-scaling contract (Wikidata x1, 1 to 20 threads), not the change itself.
  With `NONE` at 10 unrestricted because of text, the pool is not proposed for `BzReader::parallel` again on this mechanism.
- **Reported, not judged:** on the guards at 10 unrestricted, the last run's arm and the switches added one at a time (`pool-c6`, `-c6t`, `-c6tf`), CPU, peak RSS.
- **Predictions**, 10 unrestricted: text 1.04 (0.97 to 1.12), its CPU 1.15 (1.00 to 1.30); `pattern` 1.00 (0.92 to 1.08); random 0.85 (0.75 to 0.98); Wikidata x4 0.80 (0.76 to 0.86); distinct 0.78 (0.75 to 0.82).
  `pool-c6` as before (text 1.18). Text at 8: 1.02 (0.96 to 1.08); at 20: 1.03 (0.96 to 1.10).
