# The move-to-front list as an allocator of physical destinations

12 December. [Before the census](PLAN.md) · [Chosen geometry](plan2.md)
· [Stack](acquire.rs) · [Link delivery](link.rs) · [Control](../backwards/README.md)

A move can generate a final address without looking up a histogram
or even naming the letter on which the change occurred. The next
move can do the same **simultaneously**. The actual inverse can use
those addresses without a per-position translation table. Two paid
implementations below. **The machine did not reward this change.**

## Make the operand of a rank instruction a counter

Number the retained positions in column order by S and in stable
letter order by T. A run through width 16 is retained. On a wide
one retain only the mark if present. With Q:T→S the stable selection,
assign final memory addresses A(t) for each t in T. As the rank
instructions arrive, write

    N(s) = A(Q⁻¹(s)).

This is a *chronological* list of addresses in no particular
numerical order. It need not contain letter labels, explicit ranks
or individually resolved high bits. A move can allocate a whole
interval of N. Here is an online choice of A, itself an injection
on the slots of a union of pages. Its final chronological reading
in each letter gives an ordered list of intervals.

* A dormant stack entry holds a byte value. On its first thin
  request issue a new 256-slot page in chronological order. Give
  that letter to the page as owner. Store in the stack the next
  unused offset and the page number. A positive offset through
  239 admits any of the 16 widths without an overflow. On the
  next request at a larger offset, retire that page with its length
  and start a new one. A zero offset distinguishes a dormant entry.
  No need to reserve pages at block start.
* When all 256 pages have been issued and another is needed, retire
  all active entries, recording their final lengths and returning
  each one to its letter. Record the position in S. The high bits
  of N are this epoch number, so only a u16 per position is stored.
  A strip observation needs the raw L position and current F bucket
  ordinal. These are the sum of global thin and wide clocks, and
  the sum of the letter's retired page lengths, live offset and
  prior wide widths. No additional thin update is needed.
* For a second representation a zero **high** byte marks dormancy.
  Reserve 256 positions per epoch, then use 64-slot pages with the
  address of the last issued slot in the stack. Check for a page
  crossing at the actual width. The new address is the next one.
  Registers for both alternatives have size two bytes per name.
* Positive rank x followed by positive rank y selects old entries
  x and y−[y≤x]. This uses the fact that the second cannot be the
  new front. One permutation of the registers exposes both old
  addresses in reverse order at the front. A packed byte add
  updates both offsets. No intermediate stack is necessary. A
  32×32 table gives the within-lane and cross-lane shuffle masks
  in 32 KiB. The data path still needs the shuffles, additions,
  extractions, width and capacity tests, two ramp stores and
  updates of the output position. Costly wide, deep and retiring
  events can interrupt a whole pair.

Let B:T→S be the return through the wide part and W(t) the ordinary
forward word from B(t) to Q(t). The archived endpoint construction
returns B in increasing T bands, each a translation with constant W.
Each step of the backward machine has the form

    at A(t), emit ID(W(t)) and go to N(B(t)).

Both sides are now made of literal intervals. Place the pages in
stable letter order by their headers. At each band cut its T run at
page ends, and the S run at epoch ends. Read each corresponding slice
of the chronological tape, widen and OR the constant epoch and code
fields into a consecutive slice of the link table. No indexed reads
of per-byte base offsets. The initial address is N(mark). Other
anchors are N at equally spaced S positions. Accept the single
anchored orbit of exactly |S| visits as in the
[segmented verification](../replication/README.md), including
restoration of the anchors. Reverse the segment and ID orders.
A short orbit or code capacity failure can reconstruct the full
column from the page owners and the wide records. Earlier refusals
use the original front. Storage in a hole can never be a next address.

## Where a plausible fast path breaks

[Census](census.txt) from the actual rank and width instructions.
Of 15,141,602 moves, 14,187,629 are within the first 32 registers
and have width at most 16. Of these, 10,998,800 can be assigned
to complete 16-move groups without interruption. That is an
opportunity count, independent of address availability and
entropy-reader word boundaries.

[Separate C++ verifier](check.cpp) on supplied ranks and widths.
Each address agrees with independent stable sorting of the full
column. All wide records and counts checked, including on arbitrary
columns. [256,550 tests](synthetic.txt) from 51,310 small or
generated cases under five address policies. [Pinned](audit.csv)
and [summary](summary.txt) on all 431 blocks, totals here for 233
large ones. The second scheme with variable page size has two
additional controls, of 32 and 128 slots.

| Page rule | Paired moves | Physical slots | Live fraction | Segments of 16-bit names |
|---|---:|---:|---:|---:|
| 256 first | 13,388,642 | 36,338,176 | .7311 | 649 |
| 256 second | 13,400,184 | 34,636,800 | .7670 | 602 |
| 128 second | 13,213,014 | 30,436,992 | .8729 | 547 |
| 64 second | 12,834,266 | 29,004,096 | .9160 | 536 |
| 32 second | 12,066,656 | 29,020,672 | .9155 | 539 |

At 32 more crossings cancel the shrinking terminal waste. [Separate
acquisition](bill.cpp), after supplying ranks and widths. The first
four rows take medians of 61.0, 70.5, 75.9, 87.8 ms for an x1 of
large blocks over [eight rounds](bill.csv) after warmup. [Callgrind
3.24](bill.ir) gives 590M, 630M, 650M and 662M instructions. There
was a brk growth warning. The native and simulated output checks
agree. This test excludes Huffman, digit conversion, inversion and
writing.

## Paid Rust test

[Adapter](adapt.py) in a scratch archive. Retain the existing detected
AVX2 kernel up to and including its two masks of literal and run bits.
At this point the old buffers of records are not trusted. The
alternative accepts a completed new representation only with a
valid length, root and the old admission and cap. The 64-symbol
boundaries can prevent pairing. All new module code forbids unsafe.
The adapter hooks a safe target-feature function into the existing
matching target-feature context after both bitmap lengths have
been set, before any pointer into the old record allocation is taken.
On successful acquisition the record vector is empty and untrusted.
Only the modified Open consumer requests this mode and it tests
readiness first. Scalar fallback clears the flags. The experiment
is for the named reader paths on x86-64 only.

[Audit](linked.csv) with arithmetic overflow checks. For each
of both layouts verify **every sparse transition and word** against
dense Ψ from the reconstructed column. Independently compare the
multiset of (length, live, extent, wide) against the C++ calculation.
[Totals](tallies.txt) both on all 233 large blocks, 26,567,581
visits and 30,679,552 speculative advances. The two paths used
12,974,344 and 12,446,510 paired moves. The largest extra name
buffer was 524,288 bytes, plus page headers, order, rods and the
extra sparse address space. [Certification](cert.txt) on all four
release binaries with x1 against libbzip2 and every byte of 1,724
blocks on x4, no pool fallback at 1, 3 or 9 workers. [Altered and
generated](altered.txt), 37 valid cases, a concatenation, 225
changes or truncations with 222 error reports. Sample checks,
not a claim about arbitrary malformed streams.

[Raw](timings.csv) and [score](ratios.txt). Same real pool with
ordered lending, CRCs and fold, four-core quota Xeon VM, compiled
for Skylake. Median paired wall ratio to the **forward tour**.
In parentheses rounds below 1. At three workers the observed
paired ratio range is wide, .746–1.231 for the large pages.

| Workers | 256 first | 64 second | Prior fused local ranks |
|---:|---:|---:|---:|
| 1 | 1.0484 (1/8) | 1.1378 (0/8) | 1.0606 (1/8) |
| 3 | 1.0344 (5/16) | 1.0318 (7/16) | 1.0143 (9/16) |
| 9 | 1.0233 (3/8) | 1.1560 (0/8) | 1.2072 (0/8) |

[Tour](tour_sk.ir), [large](large_sk.ir), [small](small_sk.ir),
Callgrind on x1 verification. The full trials take 3.654B, 3.660B
and 3.817B instructions respectively. The first page path alone
uses 878M in acquisition and 133M in wiring. The tour uses 448M
in the Run front and 448M in the queued first pass before wiring.
Call boundaries differ. The new addresses prepay some work which
used to come later. **Reject this physical object**. It still has
to name every visit, and now some names occupy more address space.
No i9 conclusion. The question left is whether the addresses can
*also* be the final word codes.

## Reproduction

Prepare the [pinned fixtures](../diagonal/replay.sh) in data. Use
a scratch path w, both absolute. g++ 14.2, rustc 1.99.1. Run here.
The supplied events bill and final profiles require Valgrind and
its headers. The sources use the archived inverse-design commit
12d5507aaeedc349670b2d10fdbaa901b0cfa8a0.

~~~sh
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
for t in census check bill
do
  g++ -O3 -g -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt "$t.cpp" -o "$w/test-$t"
done
"$w/test-census" "$data/blocks" >census.txt
"$w/test-check" >synthetic.txt
"$w/test-check" "$data/blocks" >audit.csv
python3 sum.py >summary.txt
"$w/test-bill" "$data/blocks" "$w/rp.dat"
"$w/test-bill" "$w/rp.dat" 9 >bill.csv
valgrind --tool=callgrind --collect-atstart=no --callgrind-out-file="$w/bill.cg" "$w/test-bill" "$w/rp.dat" 1
for mode in control audit pages
do
    bash build.sh "$w" "$mode"
done
bash ../backwards/build.sh "$w" fused
bash test.sh "$w" "$data"
bash profile.sh "$w" "$data"
~~~
