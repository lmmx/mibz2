# A physical test of adjacent names

Test the [forward construction](../couples/prewire.md) at 8 regions
of 4096 and 8 names per spelling entry. One token in u16 per
transition, one spelling entry per aligned group of 8 positions.
Use the real production queues. Shortening their epoch to 4096
gives both the tallies and the retained low ordinals in an existing
buffer. The first pass through the bands can allocate names and the
spelling dictionary without reading the ordinals. The second pass
pays a gather from those names per visit. Reserve 96 low words for
absorbing stops. Every anchor now has a permanent stop number even
in the absence of its full address. The writer needs the high three
bits of the previous token and the full current token.

First test the whole paid path. Separate losses due to the new queue
epoch, and compare with a supplied ordered program only if needed.
Do not assume savings in active lines turn into a throughput gain.
