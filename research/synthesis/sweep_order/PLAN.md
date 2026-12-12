# When both wavelet orders are present

[Seat B](https://github.com/lmmx/mibz2/blob/3cb436037/docs/journal/2026-12-08-exchange/2026-12-12-1233-seat-b-permutation-rounds.md)
asks whether a known packed vector can take the action of an index
map in a single sweep, given all copies of the masks for both
directions. Test the one-message obstruction. Hide a threshold in a
late mask so that the known vector answers inverse-image queries. The
complementary destinations then rotate. A straightforward choice of
dummy destinations leaks this rotation. Try coding the rotating
part using bit positions following 11, skipping other positions.
Test the physical key order and prefix across all small queries,
independently check the full sorted ternary text, count the possible
suffix advice across the data permutations, and include the naive
rotation as a negative control.
