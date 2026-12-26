# Read-only evidence behind the finish job

[Rule](../VOLUME-RULE.md), `ec60c8cef`. Work only in the scratch
archive described in [the first comparison](../S-HARNESS.md). From
the repository root, keeping those inputs and existing block logs

    d=$P/volume
    python3 -B "$d/build.py" "$S" stage
    python3 -B "$d/build.py" "$S" build
    python3 -B "$d/build.py" "$S" run
    python3 -B "$d/check.py" "$S"

Both arms start with the original link oracle, byte comparison and
per-stream proof. The only additions are at successful capture and
after `Decoder::plan` returns. The count for capture arrives separately
from the page walk. No change to the spelling implementation, no
clock and no side information supplied to the decoder.

* `tape` counts two bytes per code. `paged` counts 512 per visited
  page. Only the former enters the published payload. `next` counts
  the two-byte page links followed. Segment descriptors include
  start, end and item count. Codes are checked against the width
  table. `used` counts distinct code numbers within each block.
* `slots`, `widths` and `long` count the complete live table lengths
  in bytes. Reachable entries are included even if the dictionary
  contains a dead prefix or suffix. The witness never interprets
  word contents, packing or CRC. A repeated dictionary reference
  does not add to this stock.
* `pre` and `runs` count live fallback data in bytes. Spare pages,
  inactive allocations and allocator history are excluded. The three
  capacity readings keep that storage visible separately, including
  the boxed Program itself in `header_cap`. Their sum over plans counts
  a reused allocation every time it comes round. It is neither peak
  physical memory nor memory traffic.
* The verifier matches every original field in the already signed
  per-block comparison for the corresponding layout and arm. It checks
  logical stock across all four builds and the repeated or overlapping
  input portions. The reported program share uses published payload
  as its denominator. Queue handles and capacity are separate.

## When the ownership trace gives only two totals

[Rule](../OWNER-RULE.md) at `c7548b016`. Run the small exhaustive
checks with `python3 -B "$P/volume/owner.py" test`. Once the full
audit is available, use `python3 -B "$P/volume/owner.py" audit "$S"`.
This consumes local proof files only. No schedule is sampled.

Let y and v be a block's output and stock. Y and V are the file
totals. If job ownership changes on an unknown subset of blocks,
the largest possible difference between changed shares of output
and stock is

    sum |v/V − y/Y| / 2

The two normalized vectors each sum to one. Hence the sum of their
positive differences equals the magnitude of their negative sum.
Taking exactly the blocks with positive difference attains this
bound. Replacing y with 1 gives the analogous risk of using the
fraction of jobs. The emitted witness states its count, stock and
denominator mass, without disclosing an index.

When the changed count c and changed output D are both known, any
number b gives an upper bound for the changed stock,

    b D + sum of the c largest values of (v − b y).

At b = 0 this is the ordinary count-only bound. The upper bound
is convex in b, as it is the maximum of affine functions over all
subsets of size c. Any maximizing set gives a supporting slope
D minus its total output, including at ties. The code keeps the
smallest bound seen in a subgradient bisection, using **integer**
numerators with denominator Y + 1. A step changes the bound by less
than one byte. Outside ±(max v + 1) the ranking already prefers
minimum or maximum output lexicographically. For an admissible D
there is no need to search further. Even early termination would
give a valid enclosure. Round each upper bound down to an integer
number of bytes. Apply the same method to the complementary jobs
to obtain a lower bound. Integer assignments need not attain the
endpoints.

If all we know is at least half the output changed hands, allow
fractions of jobs. Select the lowest v/y first, taking the final
job only as far as needed. Switching any positive amount to a more
expensive job cannot lower this stock. Rounding up to bytes gives
a lower bound for an integral selection. This relaxation also works
for a pooled output share over identical repetitions.

No assumption that publication changes cache, CPU or NUMA placement
enters these calculations.
