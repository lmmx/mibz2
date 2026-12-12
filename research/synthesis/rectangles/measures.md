# Count independent scalar tables

Try complete ordered balanced dyadic trees, optionally contracting
retained equal-letter runs in X first, or choosing a frequency-shaped
Y on letters (a permutation of the physical buckets can be reversed).
At an X by Y cell, call the scalar active if both row sums and both
column sums are positive. The four determine a range of exactly
1 + min of the four counts for the lower-left cell. The number of
active scalars is a structural property of a given assignment once
the trees are chosen. At any letter node it is also the number of
mixed-colour branching nodes in the X tree induced by that node. This
is at least the number of changes of side in the restricted word.
Compare to bytes, ranks and actual BWT observations. Include a
stable target rank tree and distinguish it from a letter tree.
