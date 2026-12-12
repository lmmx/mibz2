# Follow the widths, not a guessed final position

The [first-destination test](../onsite/README.md) eliminates the
dictionary and spends fewer instructions, but loses time. A different
resource is visible from the induction state itself. If two widths
are equal, both words can be consumed. If one is larger, the wider
word must survive and the other becomes their product. Thus the
sum of the lengths of one realization per active word increases by
exactly the length of the survivor at a strict split and by zero
at a tie. A split with an empty side counts too. This offers an
implementation without forcing any declaration in the consumer.

Test with the same paid order as before. Make every value a slice
of a flat arena. Compare writing everything in allocation order
with retaining one authority per live value that can consume the
remaining space on either side. Neither arm builds a spelling DAG
or hashes its contents. There is a capacity cap and a fallback
because even when the sum of live lengths is bounded by n,
repeated copying may be quadratic.
