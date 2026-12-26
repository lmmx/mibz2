# F5. Where to prove a short store

Use `python3 "$p/runs.py"` after the F0 trace. [The census](results/runs-train.json)
agrees in D and J using the 117 training Programs only. Split at LONGs
and page seams, including the empty run after a LONG at a seam. For
each run check the interval of committed output, the terminal visitor
and the group quotient and remainder. A group here means **sequential**
copies with an early exit at the first LONG. None of the later codes
need to be inspected on that exit.

| Width | Whole groups | Short visits in them | Of leftover shorts, fraction before LONG | Whole coverage forecast |
|---:|---:|---:|---:|---|
| 2 | 5,928,884 | 97.14% | 92.21% | — |
| 4 | 2,819,763 | 92.40% | 91.43% | 89–97% |
| 8 | 1,279,720 | 83.87% | 90.87% | 76–91% |
| 16 | 526,672 | 69.04% | 90.59% | 60–84% |

The before-LONG prediction (≥90%) holds at each width. There are
892,463 runs, including 272,336 empty ones. A handler called once
per nonempty run would be charged at least 620,127 times. A rebase
paid after each LONG or page has to cover even the empty runs.

### Destination

For a page with at most 256 codes, a sequence of shorts advances by
at most 4,096. In a view of 4,111 bytes every possible short store is
safe with an offset masked to 12 bits. Before a store there can have
been at most 255 earlier short codes, giving offset ≤4,080. No wrap
occurs on a valid page. With long words between runs, rebase after a
LONG when needed. A 16-bit offset in a 65,551-byte view allows MOVZX
instead of a mask. It either needs an end policy or must give up more
of the block.

| View | Nonempty runs fit | Shorts outside | LONGs outside | Actions ≥129 outside | Their omitted bytes |
|---:|---:|---:|---:|---:|---:|
| 4,111 | 99.51% | 61,154 | 3,866 (0.46%) | 0.44% | 0.41% |
| 65,551 | 92.39% | 932,247 | 62,455 (7.47%) | 7.15% | 7.02% |

These simple policies hit the predicted >99% and 5–12% ranges. A
view starting at the smaller of the current position and total length
minus 65,551 can retain the short tail down to 4,111 remaining bytes.
It costs the base choice and relative offset. When the block has fewer
than 65,551 bytes, spell it exactly. In every case one may use the
earlier exact copy and omission algorithm on a terminal suffix,
provided its cost is charged.

### Dictionary

The sealed dictionary has 184,863 slots, of which 154,172 are short.
Only 23,765 disjoint swaps suffice to put every short first, retaining
all literal IDs. It would also be necessary to translate band and
interior metadata IDs before wiring. After that permutation the full
short range test is both the dispatch and a bounds check. An edited
word is an exception by construction. Of 12,206,459 short visits just
4,215 use an appended slot. The unedited fraction of 99.965% is above
the forecast 99.8%. These exceptions need exact copies, including
zero-width words. Keeping dense IDs avoids any change in eligibility
at the stop code.

Alternatively, make a 16-bit code imply a width 1–16 from its high
bits, with consecutive low ordinals per width. Overflow, LONGs and
edits go in an exact suffix. A scale of 8 spends two ordinals for
9–16. The first 256 codes must stay ordinary literals.

| Bits | Scale | Prefix fits without overflow | Suffix also fits, allowing overflow | Additional short escapes | Over 8 occupied lines at same page index |
|---:|---:|---:|---:|---:|---:|
| 8 | 8 | 12 | 117 | 121,165 | 0 |
| 8 | 16 | 12 | 117 | 121,165 | 1,954,286 |
| 9 | 8 | 115 | 117 | 1,965 | 6,492,340 |
| 9 | 16 | 115 | 117 | 1,965 | 2,793,203 |
| 10 | 8 | 94 | 94 | 0 | 6,494,305 |
| 10 | 16 | 94 | 94 | 0 | 2,795,168 |

Nine bits meet both predictions, fitting the prefix on 98.29% of
blocks and escaping just 0.051% of shorts including edits. Eight bits
miss the escape target, ten bits encounter the reserved-stop constraint.
The final column counts visits whose live source line shares a 4 KiB
index with at least eight others at a hypothetical line-aligned base.
It is **not a cache-miss count**. At nine bits and scale 8, such a base
puts 847,835 visits at offset 56, splitting a 16-byte load. Only the
first eight bytes are guaranteed private for a width ≤8. Initialize
the full allocation and its final guard.

The earlier [T2](../../../docs/journal/2026-12-19-hot-loop-chain-spelling.md)
looked ahead at four widths, branching collectively. A partial group
repaid that test and spilled heavily. The [branchless two-pass work](../../../docs/journal/2026-12-19-branch-misprediction.md)
paid for an extra tape and a register-domain crossing. The [deferred
writer](../deferred-tour-writer-cost/README.md) lost apparent gains
in a second layout. Use none of those as positive precedents.
