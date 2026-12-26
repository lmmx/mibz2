# F35 status at the requested stop

Stopped on 26 December 2026 at 12:57 UTC. Both verification
jobs ended by request with exit status 143 during the **Many J**
build. There is no correctness verdict for Many J or for either
Look8 layout. Do not treat the partial matrix as passing.

| Verification | D AOT | D portable | J AOT | J portable |
|---|---|---|---|---|
| Many | [Passed](../many-d-aot.txt) | [Passed](../many-d-portable.txt) | Interrupted | Interrupted |
| Look8 | Unstarted | Unstarted | Unstarted | Unstarted |

Each complete D receipt includes 5,681 block checks and 4,095
Programs across ten streams, including x4. The public API and
ten-worker direct output agree. The 425 differential cases
comprise 24 valid and 401 errors, with 402 refusals and 198
budget queries overlapping. Per build, 80,240 follower placements
include 17,670 matches, 2,006 terminal cases and 3,534 full joins.
The 1,357 page and 452 earlier boundary checks also passed.
The saved stdout and stderr here cover these finished cells and
the start of the two interrupted compiles. All the completed
per-block tables are in [the recovery archive](../../recovery/README.md).

## Static decision

All four [unobserved executables](../arms.jsonl) were compiled.
The last already-running static comparison finished before
termination reached it. [The output](../static.json) has
`verified=false` throughout. The forecast was a negative increment
in every cell with a weaker training result from −0.70 to −0.05 ms.
Both arms meet that forecast and **fail** the improvement rule.

| x4 ms saved relative to Offset | F34 paper D / J | F35 compiled model D / J |
|---|---:|---:|
| Many training | −0.127 / −0.125 | −0.322 / −0.454 |
| Many held | −0.162 / −0.160 | −0.358 / −0.488 |
| Look8 training | −0.132 / −0.127 | −0.520 / −0.597 |
| Look8 held | −0.167 / −0.163 | −0.556 / −0.664 |

Use the changed path frequencies in [the route extractor](../../../follow_routes.py).
Many needs 6,901,221 / 10,060,131 more instructions on those
paths versus 4,432,157 priced. Look8 needs 10,248,367 / 12,260,122
versus 4,115,623. Look8 D compares the same two IDs twice, first
for movement through the tape and again for choosing the length.
Preparation also repeats a 128-byte read and stack write on continued
words. The [screen](../../../follow_screen.py) charges those bytes,
library copies, the seal, capture and the new checks. These are
static costs. No physical measurements were made.

Earlier analysis failures were corrected before the static result.
The first count script imported REF from the wrong module. The
first preparation path classifier included an impossible ID above
the reserved stop as a second legitimate failed fit. Requiring the
actual fit comparison disambiguated it. The grow helper changes
with the element stride. Its path cannot be reached after exact
reservation. The two completeness checks still outstanding are
the six remaining cells and the final aggregate verification.
No `decision.json` or combined `exact.json` was issued for F35.
