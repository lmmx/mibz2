claim: decoder-composition--recency-buckets
by: codex
outcome: partial
evidence: [candidate 2388830c](https://github.com/lmmx/mibz2/tree/2388830cd8dde01917b5716322636841020521a6/research/composition-probes/recency-buckets), [measurements](../../research/composition-probes/recency-buckets/README.md), [frozen i9 plan](../../research/composition-probes/recency-buckets/TRANSFER.md)

Keep the head outside the other 255 positions. All cumulative ends
below k grow on a rank-k move. One biased byte vector computes these
changes and identifies the sole bucket losing a byte, without waiting
for its payload. Right alignment, a new group every 16 moves and a
one-pass reverse pack every 256 bound maintenance. The register-only
selection and forced packet alternatives did not earn their costs.

Default locked ab reader on production 93229941 versus the isolated
module on the Xeon 8573C VM, 21 paired rounds. Random and records wall
ratios at 1T were 0.744 [0.714,0.776] and 0.787 [0.750,0.827], at 4T
0.850 [0.804,0.899] and 0.880 [0.825,0.939]. Four-thread CPU ratios
were 0.794 and 0.809. Primary intervals span one. A second series
for RSS gave 1T text 1.057 [0.997,1.120]. Largest median RSS increase
was 1.02 MiB on 4T text. No guard block selected buckets. No claim of
primary equivalence or production qualification.

The direct rotations, 6,974 compact cases, 1,920 reader comparisons,
strict Miri, five detected mutants and 51,500 fuzz cases passed.
Compiled plan validation and a 24-cell plumbing round passed. The
independent B5 and exact-head queue reviews remain open. If fit, after
release work use one cooperative completion row for bench-recency-buckets-i9.
Require fresh head and baseline checks, then read the verified two-batch
receipt. A dense-only gain is a composition opportunity. No production
change, ready signal, queue row or release authority here.
