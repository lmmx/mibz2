claim: decoder-composition--lf-stop-distance
by: codex
outcome: partial
evidence: [candidate a59a525d](https://github.com/lmmx/mibz2/tree/a59a525dff0419856525dae075e7f0aef86ac164/research/composition-probes/lf-stop-distance), [raw data and replay](../../research/composition-probes/lf-stop-distance/README.md), [transfer](../../research/composition-probes/lf-stop-distance/TRANSFER.md)

Redirect an LF anchor to the first of 32 extra rows. The lane's address
after 32 ordinary steps gives the next segment and its overshoot. This
removes the marked-row test inside every step, leaving all 256 byte
values usable. Per-segment chunk copies consumed the original gain.
Keep strided chunks in place and record the surviving lanes only when
the width changes. One scratch array serves even the last lane.

Locked default BzReader versus the production inputs at 93229941,
Xeon Platinum 8573C VM, 21 paired rounds. Text point wall ratios
0.947 at 1T and 0.938 at 4T remain inconclusive. Both Wikidata intervals
cross one. Random and records at 1T gave 0.915 [0.869,0.964] and 0.952
[0.912,0.993]. Separate low-parent memory series, 11 pairs. Median
text RSS 23.87 to 19.13 MiB and 73.11 to 65.47 MiB. This second series
reversed 1T records wall to 1.146 [1.012,1.298]. Preserve that risk.

The transfer implementation is checked Rust. The earlier unchecked
exploratory variants stay outside the candidate. All 562 forced LF
tables restored, 1,934 paired public outputs and errors matched, five
code mutants detected, strict Miri and 48,419 fuzz cases passed.
The staged ledger now checks the retained table ramps, single array
and metadata. The default executable retained its original SHA-256.
Request independent exact-head review of bench-lf-stop-distance-i9,
then only if fit one cooperative completion row behind release work,
after rechecking the strongest baseline. Require primary text and
the dense guards to earn further work. No production or queue change.
