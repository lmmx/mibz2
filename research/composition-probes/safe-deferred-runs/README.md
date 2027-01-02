# Long runs: check the CRC from the runs, expand where the bytes are wanted, no new `unsafe`

**Question.** #4244 held a run CRC and a deferred expansion because they added `unsafe`. Does the same mechanism work
without it? The [successor entry](../../../docs/journal/2027-01-01-performance-research/successors.md) is falsified if one-byte or
runs streams keep less than half of the unsafe form's gain at 1 or 4 threads, or an ordinary file is slower beyond noise.

**Answer on the VM: yes.** One-byte streams keep all of the gain and random-length runs about 87% of it, with about half the peak memory of
0.5.42. No ordinary file is slower beyond noise once the one doubtful cell was measured again.

**On the i9: PASS** ([readback](readback/README.md)). One byte takes 0.36 to 0.41 of 0.5.42's time and random-length runs 0.59 to 0.62, at 1, 4 and 10 threads.
Wikidata and text are level, so it still has no primary gain.

## What changes

0.5.42 expands a block of long runs into a buffer of up to 46 MB, reads it back for the CRC, and copies it out. Now a block that
grows past twice its length, to at least 256 KiB, with at least 64 bytes for each run, stays compact (at most 900 KB and its
list of runs):

- **Its CRC comes from its runs.** A run of 1 KiB or more, after joining neighbours of the same byte, is computed from its length with integer
  multiplies. Everything shorter is written to an 8 KiB tile and the existing CRC kernel reads that. Only then is any byte given out.
- **Its bytes are expanded straight into the caller's buffer**, or appended to the whole output.

Three things differ from the held form:

- **No `unsafe` is added or changed.** The CRC step needs no carry-less multiply instruction. Sixteen short pieces of a block
  decide whether to look at all its runs, so the AVX2 and NEON expansion loops need no new limit and are left alone. A block the
  pieces misjudge takes the old path.
- **`set_len` in `src/whole.rs` keeps its argument.** A compact block ends the epoch, and `Vec`'s own methods append it.
- **Short runs take the old path.** Runs of 11 to 22 bytes took 1.29 of 0.5.42's time in the held form, and 1.36 in this one's first
  version (`vm/first-form.jsonl`). The 64 bytes a run is the fix. They now take 0.99.

Scope: `BzReader::new`, `BzReader::parallel`, `decode`, and `decode_parallel` where it uses the stream decoder. The whole-block
routes that `decode_parallel` and `parallel_in_memory` take at high thread counts are unchanged.

## VM timings

4 vCPUs, paired rounds, time over 0.5.42's with a 95% interval. `unsafe` is the held patch.

| streaming, file | threads | unsafe | this | peak memory |
|---|---|---|---|---|
| one byte | 1 | 0.382 [0.369, 0.396] | 0.369 [0.346, 0.393] | 30 to 11 MiB |
| one byte | 4 | 0.401 [0.383, 0.420] | 0.385 [0.364, 0.407] | 30 to 12 MiB |
| random-length runs | 1 | 0.537 [0.495, 0.583] | 0.600 [0.555, 0.648] | 19 to 10 MiB |
| random-length runs | 4 | 0.566 [0.532, 0.603] | 0.624 [0.603, 0.646] | 20 to 11 MiB |
| runs to 4,096 bytes | 1 | 0.501 [0.463, 0.543] | 0.515 [0.471, 0.564] | 18 to 9 MiB |
| runs to 4,096 bytes | 4 | 0.660 [0.634, 0.688] | 0.668 [0.650, 0.685] | 23 to 10 MiB |
| runs of 11 to 22 bytes | 1 | **1.286 [1.221, 1.356]** | 0.994 [0.948, 1.043] | level |

The random-length cell was measured again in a later session at 0.688 [0.662, 0.715] and 0.599 [0.568, 0.631], without the unsafe form
beside it (`vm/f6.jsonl`).

**Whole output, composed with #4244's calling-thread dispatch and #4248** (`vm/f9.jsonl`): one byte 0.489 and 0.493 at 1 and 4
threads, runs 0.612 and 0.603, runs to 4,096 bytes 0.534 and 0.356. The held patch, which has that dispatch too, gives 0.496, 0.501, 0.567, 0.544,
0.515 and 0.347. Alone, this change gives 0.50 to 0.76 (`vm/f2.jsonl`). `decode` gains on one byte only (0.834); runs there are level.

**Ordinary files, streaming:** text 1.020 [0.977, 1.065] and 0.975, random 1.007 and 0.987, records 1.004 and 1.010, pattern 0.957 and
0.981, all level.
**Wikidata** at one thread first gave 1.015 [1.003, 1.027] over 14 rounds. Over 40 rounds with a second copy of 0.5.42 beside it,
it is 1.003 [0.996, 1.011], and the copy is 1.003 [0.993, 1.013]. At four threads it is 0.977 [0.922, 1.035].

**Runs just under the limit, streaming, one thread, 64 rounds** (`vm/g2.jsonl`). The sample that decides whether to look at all of a
block's runs must ask for as long a run as the rule itself. At 32 and then 48 bytes a run it let through blocks that the
rule then refused, which had paid for the look. Runs of 20 to 60 bytes were 1.093 at the first limit. The independent review
found the same fault one band higher at the second. The limit is now 64, the rule's own:

| runs of | limit 48 | limit 64 | 0.5.42 against itself |
|---|---|---|---|
| 40 to 64 bytes | 1.023 [0.983, 1.064] | 1.012 [0.974, 1.051] | 1.027 [0.985, 1.072] |
| 50 to 76 bytes | **1.105 [1.070, 1.142]** | 1.013 [0.984, 1.043] | 1.009 [0.981, 1.038] |
| 52 to 62 bytes | **1.113 [1.066, 1.162]** | 1.012 [0.971, 1.054] | 1.010 [0.977, 1.043] |

At four threads all three are level at either limit. Runs of 64 to 72 bytes keep their gain, 0.904 and 0.823 at 1 and 4 threads over 20 rounds (`vm/g1.jsonl`).

**What an ordinary block pays.** Every block is sampled. CI's benchmark of an earlier head (10 rounds, AMD EPYC) had Wikidata at one
thread +0.3% [+0.0%, +0.6%], and the review suggested that the sample could be part of it. Timed alone on Wikidata's output in 233
pieces of 900,000 bytes, just after each was written, 16 sampled pieces took a median of 0.34 µs. They now stop after four where those hardly grow, which takes 0.14 µs.
That is under 0.1% of the decode in either form on this VM, so the sample does not explain all of CI's figure, which could be noise. Whole-file timing here
cannot tell: over 60 rounds the earlier form gave 1.020 [0.989, 1.052], this one 1.015 [0.976, 1.057] and a second copy of 0.5.42 1.015 [0.981, 1.051] (`vm/h1.jsonl`).
The registered form keeps its gains: one byte 0.377 and 0.402, runs 0.638 and 0.595, runs of 50 to 76 bytes 0.989 and 1.011, at 1 and 4 threads (`vm/h2.jsonl`).

**Small files gain less.** The timings above use the files of the 0.5.42 competitor comparison (20.0 and 10.0 MB decoded). Smaller
files of the same kinds, used by some older plans, give 0.469 and 0.465 for one byte and 0.734 and 0.812 for runs (`vm/g3.jsonl`).
Until 1 January, 14:45 UTC, `bench-safe-runs-i9` had registered those by mistake. It now has the competitor comparison's files.

`vm/summary.py base FILE` prints any of these. Timings before `vm/f6.jsonl` used a limit of 32, `f6` to `f9` one of 48. Only runs averaging
about 32 to 64 bytes are routed differently since.

## Checks

- **Against 0.5.42:** `differential/` compares `decode`, `decode_parallel` and both readers, in three ways of reading, on valid, cut and damaged
  files. 19,608 comparisons on the registered source, and 38,952 on its three earlier forms, gave no difference in bytes or errors.
- **Suite:** passes in full on the registered source. There are new tests for the CRC, the expansion in every piece size, the assembly, and errors that give out no byte of the
  failing block. Composed with #4244 and #4248, the library, reader and decode tests pass, `exact_capacity_is_never_reallocated` among them.
- **Miri** passes on the new deferred-expansion and assembly tests. Clippy passes with all features and with none.

## Does it ship?

Not alone. [PERFORMANCE-POLICY.md](../../../docs/team/PERFORMANCE-POLICY.md) section 2, rule 1, asks for a wall gain on Wikidata or text, and its memory
rule asks for 10% less memory on one of them. This changes neither. So it ships beside a change with a primary gain,
such as #4244's dispatch if that passes, or by the owner's decision.

## The run

`bench-safe-runs-i9`: one attempt, 48 paired rounds, ten files at 1, 4 and 10 threads, streaming. The rule is the docstring of `i9/score.py`.
It was reviewed (6584750188), ran once on 1 January 2027 at 9ef35679, and gave PASS. It is not to be rerun.
Even an exactly level change would get LOSS in about 14% of attempts, because six primary cells are each tested at 95%.
