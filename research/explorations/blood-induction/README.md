# Induction in Blood: does the language help with a mutable interval exchange?

**Closed as STOP by the owner, 24 December 2026. No further Blood experiment is planned.**

24 December 2026. Research only: nothing in `src/`, CI or the workstation queue changed. Lightweight exploratory record;
it qualifies no production change. No frontier claim or hold was taken.

**Answer: not for speed; a little for safety.** On held-out Wikidata blocks the best straight port of `eliminate_narrow`
to Blood takes 1.036 times as long as the shipped kernel, constructor included, with every arena and tape access checked
or in bounds by type. The representation Blood suggested (the last piece of each order held as a linear value outside the
arena) made Blood slower, 1.025. The same algorithm in safe Rust beats it in Blood by 4%. What Blood adds is that
forgetting to write a held piece back is a compile error; Rust compiles that bug, and then the list walk never ends.

## The kernel

v0.5.35 (`de62367f42`), `src/open/endpoint/out_scratch_flat.rs`: the constructor `rank_nodes_from_edges`, then
`eliminate_narrow` (16-byte joins) or the variant the default build runs on AVX2, `eliminate_narrow_bm8_avx2` (32-byte
joins). It is right-end Rauzy-Veech induction on an exchange whose pieces carry words: `LeanBwt.WordIET.step`, with four
cases (the last top and bottom pieces are the same; top narrower; bottom narrower; equal). The invariant is
`WordIET.Represents`: on the rows left, the exchange is the first-return map and each piece's word is the return word.

The arena is 16 bytes a piece: `u16` previous and next in both orders, a width, and a word (13-bit length, 19-bit tape
offset). Words are joined at the end of a tape that is the dead tail of the output. Rust reaches both through raw
pointers under a written invariant.

## The arms

| arm | what it is |
|---|---|
| rust-general, rust-v6, rust-bm8 | production: the general loop, `eliminate_narrow`, the shipped kernel |
| blood-v6-first | the port as first written |
| blood-v6-16, blood-v6-32 | the same loop after reading its machine code; 16- and 32-byte joins |
| blood-owned16, blood-owned32 | the last piece of each order is a `linear struct Tail`, not in the arena |
| rust-owned16, rust-owned32 | the same algorithm in Rust with `#![forbid(unsafe_code)]` |
| blood-v6-sized, blood-owned-sized, rust-owned-sized | the tape is an array of 2^19 + 32 bytes, so a masked offset needs no check |

Blood arms contain no `std.Unsafe`. No arm allocates, copies the arena or adds an indirection, and all use the same
arena and tape bytes.

## Correctness

For every arm on every block, `verify` checks that the final exchange equals the first-return map and that each retained
row's word equals its return word, both computed by walking the constructor's exchange with no elimination. It also
checks that steps, tape end and a hash of the final state equal those of the decoder's own run when the block was
captured, and that the Rust and Blood constructors write identical arenas.

* Passed: 233 development blocks (2,668,970 steps) and 89 held-out blocks (1,319,001 steps), no input shared.
* Passed: 2,000 random columns; 1,605 close an orbit (real blocks never do), 850 fill the tape, 369 hold a word with an
  escaped length. Asking for more rows than exist was refused every time.

## Speed

Held-out blocks; constructor plus elimination; rule frozen in [PREDICTIONS.md](PREDICTIONS.md) before any held-out
timing. Medians of three processes of 41 rounds; quartiles in `results/score.txt`.

| question | ratio | result | verdict |
|---|---|---|---|
| 1. Safe Blood against the shipped kernel | blood-v6-32 / rust-bm8 | 1.036, 1.035, 1.036 | slower |
| 2. Owned tail, Blood | blood-owned32 / blood-v6-32 | 1.025, 1.025, 1.024 | slower |
| 2. Owned tail, Rust | rust-owned32 / rust-v6 | 0.973, 0.978, 0.984 | not separated |
| 3. Blood against safe Rust | blood-owned32 / rust-owned32 | 1.038, 1.038, 1.037 | slower |
| 3. the same, sized tape | blood-owned-sized / rust-owned-sized | 1.039, 1.040, 1.042 | slower |
| 4. Remaining tape checks | blood-v6-32 / blood-v6-sized | 1.007, 1.005, 1.008 | level |
| 5. Reading the machine code | blood-v6-first / blood-v6-32 | 1.301, 1.296, 1.295 | slower as first written |

The Rust half of question 2 also changes the copy width (16 to 32 bytes) and the cold path, so it does not isolate the
representation. At 16 bytes on both sides rust-owned16 is slower than rust-v6 (1.059 and 1.047 of shipped).

| arm | time / shipped, held-out | instructions a step | loads | stores | code bytes | stack bytes |
|---|---|---|---|---|---|---|
| rust-bm8 (shipped) | 1.000 | 95.7 | 18.0 | 16.5 | 1,456 | 104 |
| rust-v6 | 1.044 | 91.2 | 15.5 | 15.7 | 1,270 | 104 |
| rust-owned32 | 1.021 | 109.5 | 23.0 | 17.6 | 1,478 | 120 |
| rust-owned-sized | 0.970 | 97.9 | 20.4 | 15.9 | 1,271 | 120 |
| blood-v6-first | 1.344 | 167.1 | 36.5 | 27.0 | 1,766 | 104 |
| blood-v6-32 | 1.036 | 106.8 | 18.9 | 17.0 | 1,182 | 72 |
| blood-owned32 | 1.060 | 114.7 | 19.6 | 16.2 | 1,410 | 104 |
| blood-v6-sized | 1.027 | 102.1 | 18.8 | 18.9 | 1,106 | 72 |
| blood-owned-sized | 1.011 | 104.9 | 17.8 | 16.9 | 1,263 | 88 |

Counts are callgrind's on the development blocks, elimination only, cold path included. Code size is the hot function
alone. The constructor costs the same in both languages (2.2 ns a step). A call into Blood costs about 10 ns more.

**rust-owned-sized** is 3% faster than the shipped kernel here with no unsafe code, but it was level on the development
blocks (1.007, and 0.992 in a second build), was not a registered comparison, and needs a tape of 512 KiB. Production's
tape is the output's tail, with a median limit of 338,770 bytes on these blocks. It is a lead, not a result.

> **Added later on 24 December, after the lead was followed up in [sized-tape](../sized-tape/README.md).** It did not hold.
> The paragraph above also understates what the arm was given: its 2^16-node arena (1 MiB) does not fit production's
> scratch on any block either. On 173 new blocks and two builds the same kernel is level with the shipped one, and
> relinking identical machine code moves its ratio by two points. That sensitivity applies to every ratio in this
> record, which all come from one binary: read differences of 2% or 3% here with that in mind.

## Why the owned tail does not pay

It removes the store of `next = 0` that `eliminate_narrow` makes at every step, and Blood's stores do fall (17.0 to
16.2). It adds a `prev` field to each held piece, so more live values compete for registers. Its other saving, skipping
the arena when the piece moves only past its neighbour, needs a case that occurs in 9 of 1,682,098 unequal steps.

## What it took to reach 1.036

The first port was 1.34 times the shipped kernel. Four changes, all in safe Blood:

1. **The arena's length in its type.** `requires a.len() >= 65536` is checked on entry, but the `u16` index checks stay
   in the loop. `[Node; 65536]` removes them.
2. **Scalars into the cold function.** Passing the `Tape` value whole put its address on the stack, so its fields lived
   in memory at every step.
3. **`@overflow(wrap)` on the join.** An inlined function keeps its own overflow mode, and so its own traps.
4. **A 32-byte copy loop for long words.** `std.slice.copy_within` is a byte loop. It ran on 6% of steps at about 600
   instructions each, and was the largest part of the gap that remained after 1 to 3. I had first blamed the bounds
   checks; removing all of them was worth 1%.

What is left of the gap is not explained. Building the Rust side for x86-64-v3, as Blood's is, changed nothing. The
compilers also use different LLVM versions (18 and 23), which this comparison cannot separate from the languages.

## What each language catches

`mutants.py` plants the same defect in the owned-tail kernel in each language (`results/mutants.tsv`).

| defect | Blood | safe Rust |
|---|---|---|
| forget to put a held piece back at the end | **rejected** (linear value not consumed) | compiles; the list walk never ends |
| overwrite a held piece that was never placed | **rejected** (same) | compiles with a warning; found by `verify` |
| put a piece back twice | rejected | rejected |
| read a piece after placing it | rejected | rejected |
| read a neighbour whose held width is stale in the arena | compiles; found only by `fuzz` | compiles; found only by `fuzz` |
| place a piece in the wrong order | compiles; found by `verify` | compiles; found by `verify` |
| join the words the wrong way round | compiles; found by `verify` | compiles; found by `verify` |

Linearity covers "the arena is out of date until this is written". It does not cover "nobody may read the arena until
then", which is the harder half of the raw-pointer kernel's invariant. That bug cannot show on a valid block, because it
needs an orbit to close. Neither compiler says anything about the algebra; the walk does.

## Other notes on the language

* A closure passed as an argument is spliced in, so `induce_owned` is written once over any join, and does not know how
  words are stored. That was the clearest gain in reading the code. Rust's generics do the same job.
* There are no const generics, so `join16` and `join32` are two functions; Rust has one.
* One false rejection: a `mut [u8]` parameter handed through a closure-typed parameter was refused as an immutable
  borrow (`cannot_mutate_immutable_borrow`). Capturing the bytes in the closure avoids it.
* Size: the owned kernel is 128 lines of Blood plus its join; `eliminate_narrow` is 157 lines, all inside `unsafe`.

## Limits

One 4-vCPU cloud VM (Xeon, 2.1 GHz) with no hardware counters; Wikidata only; the kernel alone, not a whole decode. An
earlier record (`frontier/dead-ends.tsv`, row 229) already found that this stage is a small share of a decode, so 3%
here would be hard to see there. Blood 0.0.21 is pre-alpha and its ownership checker's known gaps were accepted for this
work; its rejections above are evidence, its acceptances are not proof.

## Running it

A fresh clone was taken through `setup`, `inputs` and `check`, and its captures matched bit for bit. `./run.sh` does everything in `work/`; or name stages: `setup inputs check time count mutants`. Pins: Rust 1.99.1,
Blood 0.0.21 (archive SHA-256 in `run.sh`), Clang 18.1.3. `capture.patch` adds the input hook and C entry points to a
copy of v0.5.35 and leaves its kernels alone. `results/` holds the raw rows; `dev.tsv` is development, not evidence.
