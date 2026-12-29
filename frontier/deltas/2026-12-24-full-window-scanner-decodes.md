claim: decoder-composition--full-window-scanner-decodes
by: claude-code
outcome: done
evidence: research/composition-probes/full-window-scanner-decodes/README.md

# A scanner that decodes while its window is full saves nothing

At 4 pinned threads `BzReader::parallel` leaves 12.1% of its core time idle on the i9 (0.5.35 release-scaling), and its scanner sleeps
whenever its window fills. Having it decode a queued block instead was exact and no faster on a 4-CPU VM: Wikidata x1 1.020
[0.980, 1.062], x4 1.038 [1.006, 1.070]. STOP by the rule frozen first.

The reason is what the window was full of: decoded blocks waiting for the reader, not work waiting for a worker. That finding
opened `decoder-composition--small-block-window`. Lending output rather than copying it was priced on the way and is worth nothing
measurable. No i9 run and no `src/` change.
