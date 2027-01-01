# E8 • even hindsight gives too little

[Exhaustive counts](evidence/E8-score.txt) for 519,223 common cuts on
wiki (227 would overflow the current tape and are excluded) and 245,381
on h06 (no overflow). Each includes the current origin. Each of 369
blocks had some drop in proxy cost. The best per-block choices reduce
the pooled proxy only 2.281% on wiki and 4.095% on h06, missing both
11.2% and 5%. At most 2.22% fewer steps in aggregate on wiki even if
minimizing only steps. The service estimates are 1.28 or 2.69 CPU ms
on ×4. The latter buys about 0.21–0.27 ms of 103.97 ms. A cheaper
selector cannot improve the ceiling for this objective.

The search tracks lengths only for alternatives, then instantiates the
winning word tape. All baseline tapes matched the stock captures.
All winning terminal arrows, including every covered offset and exact
word, matched the release even when the partition differed. The code
sweeps both lists together, checking the translation on the start of
each common refinement and the equality of the two widths consumed.
This verifies the best alternative on valid inputs, not an API arm.
No decoder fallback, admission or scheduling change. A successor
must eliminate a different unit of work, e.g. whole retained visits
without E2's sliding recognizer.
