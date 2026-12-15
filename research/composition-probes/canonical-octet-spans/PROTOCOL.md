# Find the next certain Huffman boundary before looking up symbols

Base 0f3763b5766a79e2bdecd3658cd95af6f1f54aa3. This is the 0.5.30
decoder, unchanged since the [grouped LF trial](https://github.com/lmmx/mibz2/tree/700a948305ea1afbc7ba16538bb327d17e0b2cd6/research/composition-probes/deferred-lf-origin).
Its random-data scanner is serial across a long stream of single-symbol
root lookups. Target that bottleneck first. On records the length distribution
differs. Keep the ordinary path unless the table proves eligibility.

Closest earlier test, #3475 at 3ad476d6154e599949e57eb6d2db51d6202daafa,
issued four speculative 10-bit lookups at fixed offsets. If the lengths
disagreed it retained only one. Here the input itself gives a prefix
certificate by arithmetic on seven-bit lanes. Find the first exception
before any table result. Continue from that lane through the existing
checked decoder. No alternative starting cursor, search or bit-history
reconstruction. Earlier parallel self-synchronisation and same-table
two-cursor results do not apply. The aligned mask and composition rank
work motivate applying the test to the original word, with no tape.

## Development rule

Census and train on only the first four blocks of each VM input from the
eight-reader screen. The first headers of random show many tables with
at least 117 seven-bit codes. A common example has 127. This corrects
the initial eight-bit hypothesis. Test the interval against actual root
entries so malformed input and special symbols get the ordinary path.

Compile production compact scanning plus a common driver (1.99.1,
Haswell, one codegen unit, -O3, 32-byte branch boundary mitigation).
Compare the entire compact result, positions, headers and patches first.
Include table builds, selectors, bits and symbol storage. Count process
CPU on CPU 2 with matching fresh processes. Keep the raw rows.
Eight shuffled paired rounds, 10 scans of four blocks per process. Target
a CPU point below 0.85 on random against shipped code, no other cell
above 1.10. At most three substantive repairs before freezing a winner.
Hold the remaining blocks out for a separate 16-round full-scan check,
one scan per observation, requiring the 95% upper bound below 0.95 on
random and no lower bound above 1.05 elsewhere. Report intervals as
paired t on log ratios. Freeze a separate paid public reader decision
before full reader timing. No workstation request in this screen.
