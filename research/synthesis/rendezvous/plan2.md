# Pages of physical names

Use P=256 and at most 256 pages per epoch. Give the next page in
order to a port when it first needs one. An entry is a pair of
bytes. With offset zero, its other byte names the letter. With
positive offset the other byte names a page, whose owner is known,
and the offset counts thin positions already committed. At offset
from 1 to 239 a width of at most 16 claims the next positions and
increases this byte without a carry. Otherwise close the page,
recording its size in the tape for its owner. All pages close at
epoch end, recording also the total current thin size. Store only
a low 16-bit name per thin position in a single chronological tape.
End an epoch only on a request for another page after 256 have been
issued. Thus the epoch is constant on a long chronological interval.

For an ordered pair of positive move ranks, applying both moves to
the address stack has the two selected counters in the first two
positions, in reverse order. This gives two intervals of addresses
and the new stack in one permutation plus a packed addition. There
is no need to issue, count or identify the actual letters on these
paths during acquisition. The costs include skipped page tails and
the registers required to handle interruptions. A 32-way permute
still needs several machine instructions.

Test with the actual decoded symbols, starting also at the cheaper
supplied rank-and-width representation for a separate cost screen.
Then substitute into a real inverse. The desired outcome is a
change in the data that ever need a physical instruction. Losing
to the ordinary pair of generators signals that the two names per
action still carry too much information.
