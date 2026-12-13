# Carrying a line across a change of origin

After [the frozen comparison](PLAN.md). Its [decision](result.txt) is a miss because many more identical aligned alternatives exist than anticipated. Keep the decision. These checks are subsequent inferences using the same 341 legal alternatives.

1. Keep only changed 64-byte windows fully inside one translation, whose true source starts unaligned. For a one-aligned-source match, compute its minimum absolute byte distance from that true position. Report reach with a radius of four lines, 4 KiB and 64 KiB. Even the best match is a grant, with no price here for discovering whether any match exists.
2. Ignore alternatives. Walk the true source spans in destination order. A line needed by two consecutive tiles in a span can be read just once. More generally if source spans partition all old bytes, the number of line visits in a single scan of each span should equal ceil(n/64) plus the number of unaligned interior cuts in old coordinates. Verify that identity on all alternatives, even where one line meets several cuts.
3. With the order granted, keep a copy only if another visit to that line remains. Reconstruct every new byte with each old line fetched once. Count the largest number of simultaneous held lines between visits. Check the peak by a separate first/last interval sweep. This is a storage count for the prescribed order with indivisible lines. No claim of a minimum over other representations.

No new stopwatch, workstation request or outcome threshold. The costs of selection, assembly and delivery are open.
