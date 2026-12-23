# Dictionary line index: design note, and a kill on the rival's price

*Claim `dictionary-line-index` (owner direction, 18 December 2026, prototype batch 3, item 2).
The claim's stop test requires this note to price the named rival before any code, and to kill
the claim here if the rival is projected exact and cheaper. It is, by about two orders of
magnitude on the blocks in question. **Nothing is built**: no branch `prototype/dictionary-line-index`,
no feature, no `src/` change. The feature name would have been `dict-line-index`.*

## The mechanism that was registered

[SCREEN.md](SCREEN.md): for each block that backward search (#3689 at 23243836,
`prototype/backward-search`, feature `bwt-search`) cannot certify for a single-byte count, run
construction from the runs front already produced, then one pass over the Program tape's `links`
summing each dictionary word's post-RLE1 count of `\n`. Per uncertified full block that is
pass 1, induction, wiring and the links scan: about 5.1M Ir with front's runs reused (3.3M saved
of 10.2M for the decode it replaces if front is redone). On Wikidata ×1 it projected 923M Ir for
an exact line count against backward search's 1,111M (0.83).

## The rival: backward search certifies the count bytes itself

Why backward search leaves a `\n` block uncertified (`Worker::certify`, single-run plan): it
refuses if `T'` holds `\n\n\n\n`, or if any occurrence of `\n` in `T'` follows four equal bytes
`d^4` for any `d`, because such a `\n` may be an RLE1 count byte (value 10: a run of 14) rather
than a newline. It does not decide which.

The rival decides it exactly, locally, from the BWT it already holds:

1. The rows to resolve are already found by `certify()`: the interval of `\n`, extended by each
   distinct preceding byte `d` four times. Only rows in a nonempty `d^4\n` interval are ambiguous.
2. For each such row, walk back by LF past the four `d`s to the nearest **sync position** `s`: a
   byte that differs from its predecessor and is not itself preceded by four equal bytes. Such a
   byte cannot be a count byte (a count byte follows an aligned group of four equal bytes), so it
   is a literal that starts a run with the decoder's run counter at 1. Reaching row `orig_ptr`
   (text position 0) is also a sync: RLE1 starts afresh in each block.
3. Simulate libbzip2's RLE1 decoder state forward from `s` to the row (at most the walk's
   length). The `\n` is a count byte exactly when the decoder is then at four equal bytes.
4. For every aligned group `\n\n\n\n`, read the following count byte by one Ψ step and add its
   value.

The block's exact count is then `#\n in T' − #count bytes equal to \n + Σ counts after aligned
\n\n\n\n groups`, minus the cyclic-origin crossings `certify()` already removes.

**Exactness.** RLE1's decoder state at any position is (previous byte, consecutive count in
1..4) and resets after every count byte. At a sync position that state is certain by the
argument in step 2, so the forward simulation from it is libbzip2's own. Nothing depends on the
corpus. An adversary can make the walk long: a chain of runs, each 4 + (next run's byte) long,
makes every run's count byte equal to the next run's byte, and the walk grows by about five LF a
run (measured: 39 steps for a chain of 8, 159 for 32; [rival.py](rival.py)). A fixed cap `K` on
the walk, with backward search's existing decode as the fallback beyond it, keeps the route exact
and never costlier than backward search today.

## The price, measured on the population (not assumed)

[rival.py](rival.py) rebuilds each block's `T'` from libbzip2's RLE1 rule (blocks split by
`bzip2recover`, each decoded by `bzip2`). It asserts the formula above equals each block's true
newline count, and measures the walk for every ambiguous row. On Wikidata it reproduces backward
search's returned figures exactly: 15,730 `\n` in `T'`, 15,619 true, 233 newline blocks, **37
uncertified** (results/check-wikidata.tsv at 23243836).

| corpus (blocks) | newline blocks | uncertified by `certify()` | ambiguous rows | of them count bytes | aligned `\n\n\n\n` groups | walk, LF steps incl. the four |
|---|--:|--:|--:|--:|--:|---|
| Wikidata ×1 (431) | 233 | 37 | 111 | 111 | 0 | 5 (all 111) |
| text, `ab gen` 16 (52) | 52 | 17 | 35 | 35 | 7 | 5 (28), 6 (7) |
| runs (2; no newline in its output) | 2 | 2 | 370 | 370 | 0 | 9 (all 370) |
| records (43) | 43 | 0 | 0 | 0 | 0 | none |

Per-block rows: [results/](results/) (`rival-*.tsv`). On Wikidata the 37 uncertified blocks hold
1–12 ambiguous rows each (mean 3.0); every one is a real count byte (a run of 14), and every walk
stops at the first byte before its run.

**Cost per LF step** on backward search's index (`Index::at` + `rank_any`, `SNAP` = 512 run
records between 256-way snapshots): a binary search over the snapshots, then on average 256
records at about 5 Ir each, twice: about **3k Ir**. Rounding everything up (six LF and one Ψ a row,
forward simulation free):

| route for the 37 uncertified Wikidata blocks | Ir |
|---|--:|
| backward search today (decode each) | 37 × 10.2M = 377M |
| the tape (front's runs reused) | 37 × 5.1M = 189M |
| the tape (front redone) | 37 × 6.9M = 255M |
| **the rival (exact parse)** | 111 × 7 × 3k ≈ **2.3M** (about 63k a block) |

Whole-file exact line count, Wikidata ×1, as SCREEN.md priced it:

| route | Ir | of a decode | of backward search |
|---|--:|--:|--:|
| full decode | 2,691M | 1.00 | 2.42 |
| backward search (i4) | 1,111M | 0.41 | 1.00 |
| backward search + tape for the 37 (registered) | 923M | 0.34 | 0.83 |
| **backward search + exact parse for the 37 (rival)** | **≈ 736M** | **0.27** | **0.66** |

On the uncertified blocks the rival costs about 1.2% of the tape. The per-row walk would lose to
the tape on a block with more than about 5.1M / (7 × 3k) ≈ 240 ambiguous rows at a five-step walk.
Wikidata's worst block has 12 and text's 5. The one measured block past it is the synthetic
`runs` corpus's first block (328 rows, nine-step walks, about 10M Ir by the per-row price): 35 MB
of long runs whose output holds **no** newline at all, every `0x0A` in its `T'` being a count byte.
Two things bound that case without the tape:
- the per-row walk is an upper bound. The same resolution can be done on intervals, as
  `certify()` already does: extend the `d^4\n` interval once more by each distinct byte `e ≠ d`
  and test that context for four equal predecessors. Its cost scales with the number of distinct
  contexts, not rows, and a block of long repeated runs has few;
- a cap on the rival's work per block, with backward search's decode as the fallback, keeps it
  never costlier than backward search today.

In the uncertified fraction f the rival's saving scales the same way the tape's did, with no
crossover in f, because per uncertified block it costs a small multiple of its ambiguous rows
rather than a construction. The swept-f measurement the claim asked for is therefore not run:
it would measure the tape, which is not built.

The same parse also covers the line-numbered slice class: it gives the exact per-block `\n`
counts from which `lines(lo..hi)` picks the blocks to decode. The tape route had no other
advantage for that class.

## Verdict

**KILL, by the stop test's design-stage rule.** The rival is exact by construction (a capped
walk with decode fallback) and projected at about 1% of the tape's cost on exactly the blocks the
tape was registered to serve. The stop test's second rule ("kill, in DESIGN.md and before any
code, if the rival is projected exact and cheaper") therefore fires. For scale: the tape's
composed route projects 0.83 of backward search's route, the rival 0.66, so the tape would be
about 1.26 times the rival's whole line count. No code is written, no i9 recipe queued.

This closes the last construction-based deliverable route of lane (c) (R2-C3) for line counts.
The exact parse is not built here either: it is backward search's own later iteration (its
README's "tighter rule"), on paths that claim owns. The measured walk distribution and the
formula's per-block check above are the inputs it needs; its i9 and VM gates are its own.

## Blind-spot checks, as they apply to a kill

- **Emission order:** a count is a sum over one BWT cycle; order does not enter either route.
- **Register pressure:** not measured; no code was written.
- **Exactness:** E1 for the rival's formula is checked on every block of all four corpora above
  (assertion against `bzip2`'s output, including 7 aligned `\n\n\n\n` groups on text and count
  bytes equal to 0x0A on all of them). E2 (wrap): none for a count; the cyclic origin is a sync.
  E3/E4 (seams, streams, runts, Fallback blocks): unchanged from backward search's route, which
  the rival does not touch.
- **R2-C3's claimed 431/431 exactness for the tape** was not re-checked: the tape is not built.
