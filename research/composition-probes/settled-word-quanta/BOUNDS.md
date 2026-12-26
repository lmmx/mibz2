# F21. How long is a known output bound useful?

The [Offset](BATCH.md) speller knows two things before each page.
The page holds at most 256 codes. H, computed when installing the
post-edit dictionary, is the largest 64-byte-rounded LONG write,
at least 128 and at most 16,384. Short writes have width 16
including surplus. At every new run of shorts the emitter asks
for 4,096+H real output bytes. This covers 255 short advances
and a LONG or an all-short page. The continuation of the same
LONG is also an instruction for CRC to jump. The remaining bytes
are handled by the exact suffix. No proposed saving depends on
lengths before the sparse RLE1 edits.

## Why revisit this?

The earlier [page guard](../regword-elim-split-literal-osf/README.md)
uses a different packed tape and an evacuation limit. The [old
writer trial](../deferred-tour-writer-cost/README.md) lost on
aligned builds. A two-pass stack-buffered dispatch, extra tape,
sibling spans and an isolated inline copy all have negative
evidence in the [ledger](../../../frontier/dead-ends.tsv). Read
the entries on branch-misprediction PB2–PB4, zero-outq-transfer,
deferred-tour-writer-cost and sibling-span-tags. None of those is
reopened. The [earlier View price](BATCH.md) looked at eliminating
narrowing for an entire run of shorts. Here the short loop is
unchanged. A new opportunity arises **between** runs. The fixed
head and final rounded maximum together can also prove the only
copy that used to release the view.

On a60552acc7 the evidence lookup included the following searches.
The tool uses multiple terms on the same line.

```sh
for terms in 'page bounds' 'page headroom' 'full page' 'overstore' \
    'page end' 'remaining page' 'guard hoist' 'word extent' \
    'direct code' 'view proof' 'fixed head' 'inline long' \
    'unconditional head' 'split store' 'page length' 'page limit' \
    'short copy' 'whole page' 'width class' 'output guard' \
    'window bound' 'spelling proof' 'long head' 'early escape'
do
    python3 frontier/tools/frontier.py evidence --limit 22 $terms
done
```

## Preserve the old eligibility exactly

Let W be a power of two. The window has length W+128. For the
central case W is 65,536. At output position d, take the base
min(d, block length − window length), after checking the block
is large enough. Write r = d − base. As long as

```text
r + 4,096 + H ≤ W + 128
```

there is room even for a final extended LONG. Since H ≥128,
r ≤ W−4,096. At most 255 preceding short advances move any
start to W−16. Thus masking that start to W−1 or narrowing
to u16 at W=65,536 preserves it exactly. This also works for
width-zero edits. If fewer than eight codes remain, stop
grouping as before. After each LONG a new start satisfying
the same inequality is still within this borrow. Otherwise
check the original absolute guard and borrow a new window if
possible. An unusually large page may cross many boundaries.
A late clamp may leave too little output to continue. Both
outcomes are safe. Never truncate the running d or any end to
u16. This argument concerns starts only.

The view may precede the start of the current CRC tile. Store
a mark only after establishing the true nonnegative distance.
The scalar expression (base + start) − tile_start is exact.
The low 32 bits of (base − tile_start) + start with explicit
wrapping also agree, since 32,767 + 256 × 16,384 < 2³².
9,226 grouped actions in training have a negative first
difference for W=65,536. Zero-extend followed by ordinary
unsigned subtraction is invalid in a checked build.

## Census

[Replayed windows](results/f21/train.json) use both F17 layouts.
53,077 of 53,729 pages use grouping and 818,743 views are
originally set up. There are 776,661 LONG exits from groups,
of which 193,751 issue an action. Unchanged grouping includes
11,250,248 short visits. Terminal or otherwise exact code
still handles 21,698 LONG and 253,801 short visits.

| W in KiB | New setups | Extra setups mid-page | Clamped setups | All writes guaranteed at page entry | Negative base on an action |
|---:|---:|---:|---:|---:|---:|
| 16 | 53,109 | 32 | 756 | 795 | 777 |
| 32 | 53,077 | 0 | 1,755 | 1,958 | 2,057 |
| 64 | 53,077 | 0 | 3,760 | 4,080 | 9,226 |
| 128 | 53,077 | 0 | 7,650 | 18,996 | 23,786 |
| 256 | 53,077 | 0 | 15,359 | 40,535 | 52,639 |
| 512 | 53,077 | 0 | 30,639 | 42,924 | 108,541 |

The fourth numeric column uses H times the number of remaining
codes. Although sufficient for the last write, it could change
which final groups pass the old room check. Retaining an extra
4,096 beyond that product also guarantees every old room check.

## Full external page path

[Group transitions](results/f21/mix-train.json) and [paths](results/f21/routes-train.json)
give 765,666 exits followed by another grouped start on the same
page. 190,302 follow an extended copy. Of the 10,995 final
exits, 278 end with no suffix, 10,615 are short and 102 have
enough raw codes but fail the output guard. In all 47,944
pages call the exact suffix once. A separate proof for a full
page does not remove a call with fewer than eight codes left.

| Training page work | D | J |
|---|---:|---:|
| Repeating each group as if followed by another | 133,903,092 | 137,984,910 |
| Actual entry and ending difference | 5,309,000 | 5,410,673 |
| Total including call sites and returns | 139,212,092 | 143,395,583 |
| Stack references | 6,700,803 | 6,700,803 |

These are weighted assembly counts. The exact suffix body is
excluded and must remain unchanged or be priced separately.
No VM timing or target-machine speed follows from these counts.

```sh
python3 "$p/page_bounds.py"
python3 "$p/page_mix.py"
python3 "$p/page_routes.py"
python3 "$p/page_strict.py"
```

## Stricter proof and mark capacity

The [independent word replay](page_strict.py) found exactly the
same starts, widths, actions, suffixes and flushes as the vector
reconstruction. The first cross-check on 16 KiB assumed that a
same-page successor must use the same view. There are 32 counterexamples.
Charge a rebase for each one. [Training](results/f21/strict-train.json)
reports the count of continuing exits for which the whole guard
proves the next entry with no room check. A view carrying all
remaining writes might still change the final exact suffix. The
stricter test preserves it.

| W in KiB | Pages passing the strict test | Outcome changes | Continuing exits covered |
|---:|---:|---:|---:|
| 16 | 493 | 974 | 222 |
| 32 | 1,681 | 3,246 | 2,331 |
| 64 | 3,764 | 6,930 | 11,924 |
| 128 | 17,885 | 8,648 | 198,180 |
| 256 | 40,106 | 2,944 | 564,888 |
| 512 | 42,559 | 2,280 | 601,184 |

The number of previous real marks at a page boundary is at
most floor(32,767 / 129) = 254. No committed interval has zero
or negative width if it issues a mark. A page with 256 codes
can issue at most 256 marks. A fresh contiguous span of 256
records from the current cursor fits in 510. Its local index
before insertion fits in a byte. After insertion the count must
still represent 256. Leave the extra sentinel slot in the CRC
handoff separate. Of the 53,729 active pages, 41,305 issue at
least one mark and 48,495 start with prior marks.
