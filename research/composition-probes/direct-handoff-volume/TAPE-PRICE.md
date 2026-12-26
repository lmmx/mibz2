# Is the tape being written twice?

Yes, over much of each extension. On the four ×4 orders at ten,
**at least 78.60–79.34%** of the initialized bytes then received
two-byte codes from the planner. There is only room for the old
length of bytes outside the extension, whatever the packing of
partial pages. The 0.5.38 source's [page reader](../../../src/open/out_tail_tour/program.rs)
consumes that tape during the finish. The second write could
pay some costs currently charged to the first.

[Fixed assumptions](TAPE-PRICE-RULE.md), `aec6069bc` ·
[observed orders](RECYCLE.md) · [calculator](volume/price.py) ·
[results](volume/price.txt). These are prices on fixed, instrumented
orders. No new decoder variant.

## Keeping two initialized lengths

Leave the main initialized length alone for a successful non-Program
of up to 4,096 bytes. Give that job a separate place in its carrier.
All 792 non-Programs on ×4 qualify. Using 1,024 drops four of them
and changes the benefit by at most 1.58 MB. The two higher finite
thresholds agree here.

| Four request-ten orders | Current fill, MB | Fill removed, MB | Maximum short lengths summed, B | Live tape relocated within buffer, MB |
|---|---:|---:|---:|---:|
| Wikidata | 35.46–42.48 | 19.74–27.25 | 4,779–5,296 | 17.10–22.65 |
| ×4 | 141.62–152.22 | 122.67–132.77 | 10,262–11,346 | 145.29–146.76 |
| Held 256 | 27.67–29.72 | 8.38–11.66 | 1,063–1,135 | 11.80–17.69 |
| Distinct | 226.59–232.97 | 207.28–213.75 | 5,532–6,038 | 990.21–1,000.16 |

The last column counts tape with a different starting offset.
`page_start` works **backwards from the initialized length**.
The old and new offsets differ by up to 329,728 bytes on ×4.
The split could change locality even without a reallocation.
The extra short lengths are high water marks. A 4 KiB limit plus
a 24-byte vector descriptor on all 44 carriers would allow 181,280
bytes of additional logical storage. Neither figure bounds allocator
retention, padding or RSS.

On distinct the split sends 564 of 596 non-Programs to short
storage. Moving the other 32 too would **reduce** the savings by
2.51–3.34 MB. These large results can leave useful initialized
length for the next Program. Keeping even the small jobs separate
helps far less on held 256, where much first use is unavoidable.
At least 85.03% of the distinct fill received tape.

## What that might buy on ×4

Borrow 0.045 ns/B from the [old fit](../../cost-map/calibrate_i9.py)
for `pass1_out_zero_byte`. It was a single-thread intercept on
`Scratch::ll`, a different vector, kernel and reuse pattern. No
ten-worker direct fill rate has been measured.

* The entire current fill at that price is 0.637–0.685 ms if spread
  across ten. The split removes 0.552–0.597 ms of that charge.
* Charge 0.0093–0.0096 ms for classification, short jobs, slots
  and pages as specified. Apply the original overlap discount once
  to positive net savings. The result ranges from **0.454–0.491 ms**
  with no cost displaced to **a loss of 0.0093–0.0096 ms** with all
  of it displaced. The middle case gives **0.223–0.242 ms** against
  the 0.10–0.40 forecast. Even at twice the price and no displacement,
  the largest adjusted value is 0.991 ms.
* These prices exclude any change in the cost of reading relocated
  tape, allocation behavior beyond the specified charges and the
  order itself. The occupancy bound above is not a latency estimate.

All 52 numerical conditions met and 104 payload and tape comparisons
fell inside the earlier [aggregate bounds](VOLUME.md#what-the-owner-counters-can-tell-us). The middle
case ranks behind [all three chosen ideas](prices.txt). No fourth
build. A real guard would have to run before mutating `pre`. A known
length alone cannot predict refusal, and the
[ordinary planner](../../../src/placed/contiguous.rs) can swap
`pre` with `s.ll`. No coverage of those cases by this paper policy
is assumed. The stopped construction and small-route experiments
remain closed.
