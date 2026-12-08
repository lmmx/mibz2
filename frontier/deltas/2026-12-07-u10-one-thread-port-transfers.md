claim: decoder-composition--u10-one-thread-port
by: claude-code
outcome: done
evidence: research/composition-probes/u10-one-thread-port/README.md; research/composition-probes/u10-one-thread-port/data/physical/score.json; research/composition-probes/u10-one-thread-port/data/physical/bundles.tsv; evidence attempts bench-u10port-{wiki/20261207T024032Z,text/20261207T022517Z,runs/20261207T023845Z}-dc1797f675da

The one-thread i9 panel for `R_rec_sym` scored `TRANSFERS` under its frozen rule. `R_rec_sym`
sends each block to shipped `OpenCells` or shipped `Cells` before the open kernel touches it.
On Wikidata the routed kernel takes 0.943x the `Cells` kernel's wall under the same scanner
driver (95% interval 0.934 to 0.952, 20 of 20 paired rounds faster). Its peak RSS is 0.635x.
Text is 0.986 [0.968, 1.004] and runs 0.998 [0.983, 1.013], so neither guard is harmed. All
three panels passed their A/A gates. The deterministic 0.914x instruction ratio from Stage 1
became 0.943x one-thread wall.

Descriptively, the unrouted `OpenCells` kernel matches the routed one on Wikidata (0.947) but
costs 1.022 on text. Routing keeps the open kernel's Wikidata gain without its text cost, which
is the full route's failure that this port was built to remove. Shipped `BzReader::new` sits
2% above the `seq-cells` driver on Wikidata and text and 28% above it on the 5 ms runs file.

This is comparative development: no default changed. As PHYSICAL.md fixed before the data, the
production port is now registered as claim `u10-one-thread-port-production` (at idea: open claims are over their cap). It puts `R_rec_sym`
behind `BzReader::new`'s one-thread route through a per-block routing hook instead of the
thread-local, with a merge-base i9 comparison and a C6 review of its own registration. Ready-pin
PR #2614 closes unmerged, its bundles read.
