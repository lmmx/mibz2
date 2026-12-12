# Do adjacent writes cause the reversal?

Follow-up **after** [the depth comparison](bounds.txt). No timing or machine request. In the strict line model eleven rounds gave an eight-lane lower bound above 42 million byte times. Twenty-one gave a feasible bound below 28 million. Check all six bounds independently with an endpoint graph, and distinguish two explanations.

1. Copies writing neighbouring parts of a line have to stay together.
2. Copying from a finished source which touches such a line joins those groups into much larger units.

Remove only the second constraint. Keep indivisible copies and write/write ownership. Check whether D's feasible bound falls below F's original strict lower bound, with D and F in the same conventions as [the plan](PLAN.md). A crossing would mean that write overlap by itself is insufficient for the inferred penalty.

Charge one possible way of protecting those readers. Before a level, snapshot the union of source fragments sharing a line with any writer in a **different** write component. Count bytes per level with duplicates merged, peak bytes in a level, affected commands and total length of reads from that snapshot *including* reuse. Also count all touched width-64 lines for which such a snapshot is needed. The extra storage lives through that level and can then be recycled. No credit for overlaps of snapshot work with another level.

A read spanning more than two lines cannot collide at its interior lines. It owns every byte there as a reader and the level is byte independent. Thus the first and last line of each interval suffice even for multi-line copies. Require the independently reconstructed graph to recover every previously reported bound for both offsets.
