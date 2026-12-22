# Reimagined decoder: three end-to-end algorithms, and what killed them

*Pre-registration section, committed before any timing. The full entry follows below once the experiment has run.*

## Pre-registered prediction (algorithm P, "places first")

Experiment: `research/explorations/reimagined-decoder/src/bin/price.rs` on the
233 Open blocks of `corpora/wikidata.bz2` ×1, development VM (4 cores, 2 MiB
L2 per core, which holds a whole 900 KB block destination and therefore
*favours* P's row-order scatter). Arms: T = today's order (chase writes codes,
spell in tour order into an 8 KiB tile, CRC+copy to dst); P = length-only chase
that stores `off[k]`, then row-order put of each word to `dst[off[k]]`, then
CRC over dst. Both arms validated byte-for-byte and CRC-equal before timing.
9 rounds, round 0 unscored, alternating first arm.

Prediction: median paired P/T ≥ 1.05 (P slower), emission phase alone ≥ 1.2.
Decision rule: P survives to an i9 request only if the median paired P/T ≤ 0.95
on this VM. Otherwise STOP; no i9 run is asked for.
