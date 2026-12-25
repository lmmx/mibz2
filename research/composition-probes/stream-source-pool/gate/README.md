# Hold the back halves while blocks walk: the pool's two lost guards

Same investigation, `decoder-composition--stream-source-pool`. Code: `src/pooled/gate.rs`, feature `stream-pool`,
off by default, safe Rust. The first i9 run (`../README.md`; #3958) gave GUARD: Wikidata takes 0.754 of `BzReader::parallel`'s time at
10 unrestricted threads, but text takes 1.343 and `pattern` 1.310.

## Why text and pattern lose

Process CPU, medians of the first run (`origin/evidence` ad89b75d, sha256 382965fa):

| input | `serial`, all 10 | pool, 6 pinned | pool, all 10 | pool's wall, 6 pinned to all 10 |
|---|---|---|---|---|
| text x8 | 310 ms | 300 ms | 660 ms | 61.7 to 77.5 ms |
| `pattern` | 400 ms | 400 ms | 910 ms | 70.8 to 97.7 ms |
| Wikidata x4 | 900 ms | 910 ms | 1080 ms | 159.5 to 115.7 ms |

Four more threads double the CPU of the same work and make the call slower. So the feeder, the chain and the short tail are not the cause.
On a 4-CPU VM with a 260 MB L3 the pool's CPU on text is 250 ms at one thread and 280 ms at four.

The open kernel refuses these blocks, and they are inverted by a walk over a table of 4 bytes a row. The same cliff was measured in
November (`docs/journal/2026-11-30-text-walk-l3/`, `-snoop/`): with the same instructions and the same cache misses, eight workers
spread over ten cores use 1.34 times the CPU, and six use 1.01. `BzReader::parallel` runs six workers there since 0.5.35, which took 18% off text.
The pool runs ten whole blocks at once. What was missing is a cap (`fallback-walk-footprint`, question 4).

## The change

At most C threads run a block's back half (MTF, inversion, RLE1, CRC) at once, and only while at least three of the last four large
blocks (256 KiB or more) walked. Reading symbols is never held, so the other threads read ahead. A block the open kernel takes never
waits: with C as low as 2, no block of Wikidata x4, the 1,200 distinct blocks or zeros was held.

**What it costs where there is no cliff** (that VM, 4 threads, C = 3, paired): text 1.135 [1.094, 1.178] and random 1.120 [1.075, 1.168] of the
uncapped pool. The back half is about 85% of a text block. So the cap belongs at measured placements, not everywhere.

## i9 registration (frozen before any i9 data)

`bench-stream-pool-gate-i9`: `run.sh`, `i9.py`, `validate.py`, with the first run's inputs, binaries' settings and timing: one decode a process,
arms rotated, 12 rounds and a dropped warm-up, 1.5 s settle. About 50 minutes. Every arm's output is compared on every input first.
Because each process decodes once, no arm is given output pages an earlier call already touched; that skew needs repeated calls in one process
(`../../front-written-rank-table/README.md`).

- **Baseline:** `BzReader::parallel` on the same file and threads, in the same binary.
- **Placements:** 10 unrestricted (both builds), 10 pinned, 8, 20 and 4 unrestricted, 6 pinned. At 20 the pool runs ten threads. At 4 it runs five, the spare
  core the in-memory pool has at 2 and 3 threads; `BzReader::parallel` already runs six there.
- **Rule at a placement** (PERFORMANCE-POLICY section 2; wall, paired geometric mean, 95% t interval). It passes if
  - Wikidata x4 and distinct both have an upper bound of at most 0.95 (in both builds at 10 unrestricted);
  - no guard's ratio is above 1.05 (text x8, `pattern`, random; zeros too at 10 unrestricted, where text and `pattern` must pass in each build);
  - text is not slower beyond noise (tested in each build), or the better primary's conservative gain is at least three times text's loss.
- **Choice of C:** the first of 6, 5, 7 that passes at 10 unrestricted, and that C alone is judged at the other wide placements. If none passes there, no wide
  placement is admitted. At 6 pinned, the first of 5, 4. A C that held a block of a primary input is refused. This is read from every primary
  decode of the run: the untimed exact pass, which runs caps 7 to 4 on them, and the timed ones.
  So the primaries are timed at C = 6 only at the wide placements, and at C = 5 only at 6 pinned: a cap that holds none of their blocks does not
  change their decode, and those times stand for the other caps.
- **Dropping the cap:** if text's CPU is above 1.8 of `serial`'s at C = 6 and also at C = 5 (default build, 10 unrestricted, paired geometric mean), the
  back half's concurrency is not the cause, and no capped placement is admitted at any C. `all_4:w5` has no cap and is still judged alone.
- **Outcome:** `ADMIT` with the placements that pass, or `NONE`. ADMIT justifies the adoption change to `BzReader::parallel`'s dispatch at those placements, with its own
  review. The run changes nothing itself.
- **Reported, not judged:** CPU everywhere else, peak RSS (in MiB too, for section 2 rule 4), and the in-memory pool with and without C = 6 at 10 threads. That pool ships
  uncapped, and its guards were last judged against a stream decoder with eight workers, not six.
- **Predictions** at C = 6, 10 unrestricted: text 0.90 (0.75 to 1.05), `pattern` 0.95 (0.80 to 1.05), random 0.78 (0.70 to 0.90), text's CPU at most 1.3 of `serial`'s, primaries as
  before (0.72 to 0.80). 6 pinned, C = 5: text 1.05 (0.97 to 1.12). 4 unrestricted on five threads: Wikidata x4 0.95 (0.90 to 1.02). `mem-c6`/`mem` on text 0.7.
- **Corrected before any i9 data** (24 December): at 6 pinned the scorer did not apply the refusal of a C that held a primary's block, and cap 4 was never
  run on the primaries. Both now follow the rule above. After the review of 08f19a2a (6495357117): the CPU condition stood
  under the predictions, and the scorer did not apply it; it is now in the rule, with its cell named. Text and `pattern` are tested in each build, where the
  scorer took the build with the larger ratio and so could miss a loss resolved only in the other; this is stricter. No cell, threshold, order of caps or prediction moved.
- **For an adoption change, not this run:** `OpenCells::invert`, `invert_in_place` and `invert_checkpointed` do not reset `took`, so a column-route block after
  an open one on the same thread counts as not walked, and mixed inputs are held less than intended (the same review, read from the code).
