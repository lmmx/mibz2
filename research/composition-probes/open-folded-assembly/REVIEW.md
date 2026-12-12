# Independent reproduction and integration review — 10 December 2026

Reviewed PR #3003 at `6aff86e2e1ff932ceb0dbf891e38cc95cd79ad1f` in a
separate clone and checkout instance, under the reacquired investigation.
Verdict: **PASS as scoped evidence; retain the dense-table STOP.**

## Reproduction

The existing `run.py` ran unchanged with GCC 14.2.0 and the repository's
Rust 1.99.1, `RUSTUP_AUTO_INSTALL=0`. The twelve windows were extracted from
bench-data `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`; its input hash
checks passed. The nine manifest file hashes, input-spec hash and unchanged M2
assembler hash also matched before the run.

```sh
RUSTUP_TOOLCHAIN=1.99.1 RUSTUP_AUTO_INSTALL=0 python3 \
  research/composition-probes/open-folded-assembly/run.py --windows PATH
```

`data/blocks.csv`, `data/totals.json`, `data/synthetic.txt` and
`data/corpus-parity.txt` reproduced byte for byte. Both inherited assembler
unit tests passed; the 45 synthetic cases and 466 arm-block cases passed
with scalar and detected kernels. The original compiler-specific test log
and manifest are retained unchanged; this review is the second-toolchain
receipt, not a replacement for the first run.

An independent CSV check summed every traffic category to each row's total,
matched block/CRC/encoded-length/retained-rank identities across all 233 pairs,
and confirmed folded total fills exceed baseline in every pair. Dense-table
initialization alone exceeds baseline in 227/233 pairs, **not every pair**.
Its aggregate 26,567,581 cold fills exceed the complete aggregate baseline
23,224,949; the submitted aggregate obstruction is correctly scoped.

## What the result establishes

- **Storage and consumer correctness:** ordinary packed donors, retained
  through assembly, feed the unchanged M2 slice consumer without a hole-repair
  pass. Corpus assertions check concatenated encoded bytes, original CRC,
  scalar/detected output parity, donor bounds and landings. Synthetic cases
  cover slab/RLE1/CRC boundaries, later-text and off-cycle donor storage.
- **Cache model:** `Memory::touch` implements the declared 1024-set, four-way
  cold LRU with disjoint logical regions. Full initialization, mapping,
  descriptor traffic and the additional M2 scan remain charged. The model
  intentionally uses the round-68 logical schedule; it does not reproduce
  all issued speculative reads of compiled Open. The full-scan envelope and
  simplified output carry/CRC timing also prevent calling its totals physical
  miss counts. The decisive dense initialization loss needs no such claim.
- **Physical measurement:** none here. The reproduced Rust execution checks
  bytes and errors; neither runtime, hardware misses nor target throughput
  was measured. No production or queue change is justified.

## Superseding journal read at `f5a6a26855acb0006303d4200a27974bb1fdd95b`

The original 13:11/13:22 reconciliation correctly distinguishes in-band
publication from these dense arrays. The 13:39 instruction screen and
13:55 independent Callgrind control subsequently stop **walk-time
observation**: about 1.46 instructions of room per live dispatch remain in
the supplied-job control, against roughly 24.5–26.7 of observed bookkeeping.
Those are scoped instruction results, not an i9 latency loss or a universal
instruction lower bound.

The 14:10 `2026-12-10-gap-catalogue-chatgpt.md` further supplies an exact
pre-walk gap catalogue from wired queues. Existence is therefore resolved for
that construction, but its inner joins alone cost 224.90M instructions;
T113 remains stopped. It also explicitly rejects treating five logical
operations as a universal five-instruction floor. These later findings are
read, not independently rerun by this review, and do not alter the frozen
dense-table verdict.

The immediate experimental dependency in that journal is plain Rust M2
at four versus eight lanes, with unrolled sixteen as a control, separating
instructions, cache refills and overlap. Any renewed copy proposal first
needs a materially cheaper paid catalogue and its own complete cost case.
No compact-tag implementation is duplicated, dense table revived, or i9
work requested by this review.
