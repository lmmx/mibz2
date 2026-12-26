# F8. Make the copy prove the omission

A Program already has **post-edit** word lengths and page order.
The earlier grouped test paid an increment per short, a separate
load to distinguish exceptional shorts, and 50–51 instructions for
an ordinary four-lane CRC step. The latter two were absent from the
paper price. How much of this can be removed using the same facts?

Run `python3 "$p/quanta.py"` after F2. The [paired
counts](results/f8/quanta-train.json) agree in D and J. Only the first
117 accepted Programs enter. At the observed start of each live short
ID, take its first occurrence from the verified output. Check every
byte of all 12,206,459 short occurrences against its own representative,
including 19,136,573 committed bytes and no overstore bytes. This is a
diagnostic cross-check. It does not replace decoding via either path.
20,827 short slots lack a visit. Count those as distinct.

## The same token is a length and a bound

Take a short of width w, including w = 0 after an edit. In a power of
two class of 512 cells, use token `(w << 9) + ordinal`. Assign one or two
8-byte cells, or the corresponding number of 4-byte cells. Every ID
strictly below 8,704 now contains its own unbiased width, with a table
address at an x86 index scale. This includes the original 256 literals
at 512 through 767. The three pre-edit single-byte tests in interval
RLE must recognize these. The stock narrow-literal emitter also needs
its old IDs if enabled. ID zero can now mean an empty edit. Never use
zero as a terminator or turn a zero-width payload into a literal.

Keep an ordinary suffix until a successful edit. Its high water mark
includes **all** edits, even those that will move back to their width
class. If any short cannot move, that block lacks the strict proof.
Keep the original dictionary or a valid scalar fallback. Also reserve
the existing stop and use the unmodified raw word count for the
deferred-only decision identified in [F7](GROUPS.md).

| Construction | Fit including edits | Strict | Short visits outside | New visits returned by edit |
|---|---:|---:|---:|---:|
| Width 1–16, 9-bit ordinal, 8 B, keep edits outside | 117 | 0 | 6,180 | 0 |
| Width 0–16, 9-bit ordinal, 8 B | 117 | 114 | 2,368 | 3,812 |
| Width 0–16, 9-bit ordinal, 4 B | 117 | 113 | 3,170 | 3,712 |
| Width 0–16, 10-bit ordinal, 8 B | 94 | 94 | 145 | 4,070 |
| Width 0–14, 10-bit ordinal, 8 B | 116 | 0 | 86,712 | 3,745 |
| Low nibble through 15, 512 rows of 16 cells | 117 | 0 | 21,179 | 3,906 |

Outside counts include all blocks, even where the wire would require
fallback. Width 0–16 with 8-byte cells covers 102,596,482 bytes and
805,560 LONGs strictly. It therefore meets the 90–99% block forecast
at 97.44%. Width 0–14 with exact exceptions meets ≥90% admission and
0.1–1.0% escapes at 99.15% and 0.710%. The high-water test alone
does not grant a fast path. Original routing and every spelling,
including the final short after the last LONG, must be preserved.

In the two-byte class 18,908 of 39,518 distinct sealed IDs name a
duplicate spelling. **47.85% misses ≤20%.** The three-byte rate is
65.09%. There is no standalone hash credit. M3b has already paid
that cost in a losing approach. A new reason to consider duplicates
would have to be eliminating a *whole* fallback or a *whole* test.

## Guard room and what follows a jump

The final LONG tapes sum to 4,025,609 bytes. 111 Programs, covering
99,896,009 output bytes (94.87%, forecast ≥90%), fit in 65,536 bytes.
The latest start fits u16 in 112. The maximum tape is 138,476 and
the longest dictionary entry is 8,693. Extending every smaller tape to
65,536 would add 3,812,810 initialized bytes before final padding.
For destination views with 128 extra bytes, 12,143,602 short visits
(99.49%, forecast >98%) can start or continue after rebasing at the
most recent LONG or page start. This bound excludes the final partial
group overhead. The 62,639 clamped starts need access to earlier
**block** bytes, even when the current page is smaller.

| Head | Omitted visits | Omitted bytes | One more 64 | No gap | Rounded LONG stores, B |
|---|---:|---:|---:|---:|---:|
| 32 | 603,771 | 81,009,493 | 360,881 | 145,024 | 110,923,456 |
| 64 | 327,364 | 67,747,705 | 123,833 | 74,912 | 111,205,120 |
| 96 | 242,890 | 61,036,846 | 71,310 | 41,729 | 125,763,200 |
| 128 | 203,531 | 56,473,524 | 60,547 | 17,086 | 143,734,912 |
| 192 | 142,984 | 46,825,473 | 57,698 | 5,324 | 184,190,016 |
| 256 | 85,286 | 34,211,041 | 36,355 | 4,231 | 228,520,128 |

These store counts grant enough final guard, before narrowing the
terminal slice. The count of actual LONG payload is 86,158,697 B.
A gap stops at either the next selected word or the flush boundary.
At 128, **29.75% misses ≥30%** for one continuation and **8.39%
misses <5%** for empty gaps. Smaller heads make empty gaps more
common, as high as 24.02% at 32. This matters to the cost of the
jump even when it reads no committed gap bytes. No change of threshold
from external chunks or reassignment of the failures.

## F8a. Which tests pass together?

Run `python3 "$p/admission.py"` to create the per-Program rows in
SQ_DIR and print the [receipt](results/f8/admission-train.json).
Replaying the 117 rows in either layout reproduces every F1 control
total. Test support on the same block before summing, retaining all
unused codes. Admission here is an arithmetic upper bound. Nothing
is inserted into the real Program. The direct record option spends
one cell-aligned extent for a two-byte header followed by the whole
word. It also reserves the original dense suffix for every edit,
then moves each edited LONG beyond that suffix. For the fixed-head
version allow the continuation pointer in the existing descriptor.
Use 8-byte cells and the actual stop as well as the stated bit cap.

| Support condition above the 8-byte short prefix | Blocks | Of all 117, bytes |
|---|---:|---:|
| Original slot with u32 start and end | 114 | 102,596,482 |
| Every LONG start fits u16 | 109 | 98,097,105 |
| Entire tape fits 64 KiB | 108 | 97,197,221 |
| Two-byte aligned starts in u16 cells | 113 | 101,696,752 |
| Four-byte aligned starts in u16 cells | 114 | 102,596,482 |
| Direct address, 14-bit code, 8 B cells | 108 | 97,197,221 |
| Direct address, 15-bit code, 8 B cells | 114 | 102,596,482 |
| Fixed 128 B plus header, 15-bit code | 114 | 102,596,482 |
| 32 ordinals per width at 17–128 | 107 | 96,296,890 |
| 64 ordinals per width at 17–128 | 114 | 102,596,482 |

The 16-bit starts and both direct 8-byte forecasts hold, as does
the 32-ordinal lower bound of 75. **The fixed head misses <90.**
The extra slot pressure reaches 17,782 IDs on one block, but that
block has the room. No other block exceeds its own wire limit with
the 15-bit cap. It would be incorrect to compare the largest
dictionary with the smallest stop across unrelated Programs.

For the 114 strict blocks, the 128 head and eight-way loop account
for 1,213,774 full groups, 784,358 early exits and 246,640 terminal
shorts. 11,395,561 of 11,642,201 shorts take the fast path (97.88%,
forecast ≥97%). There are 826,972 views including 58,349 that have
to clamp within the block. 21,202 LONGs are among the exact exits.
The 200,687 129+ hits represent 55,787,073 bytes including 195,926
such hits on the grouped path. Charge all 200,687 action writes.
