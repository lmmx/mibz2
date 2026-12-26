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
