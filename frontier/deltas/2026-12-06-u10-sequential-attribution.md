claim: decoder-composition--u10-sequential-attribution
by: claude-code
outcome: partial
evidence: research/composition-probes/u10-sequential-attribution/README.md; research/composition-probes/u10-sequential-attribution/data/callgrind_ir.tsv; research/composition-probes/u10-sequential-attribution/data/analysis.md

Where does U10's one-thread i9 advantage over the shipped decoder (0.777x wall, 0.67x RSS on
Wikidata) come from? A twelve-arm one-thread ladder from shipped `BzReader::new` to U10, all
byte-exact on Wikidata, text and runs, attributes it by deterministic instruction counts: U10
executes 0.756x the shipped instructions on Wikidata, split roughly 42% shipped `OpenCells`
instead of `Cells`, 24% the probe's fused front end, and 34% U10's own Open-kernel mechanisms.
All of the memory advantage is already present in shipped `OpenCells` (0.477x peak RSS). On
text, header routing (#2483) is what keeps the probe neutral (1.011x instructions; 1.90x
without it). VM wall timing was VOID on all three corpora (control spread 1.28-1.31 against a
frozen 1.25 gate), so there is no wall attribution. Suggested smallest port, for a physical
test: `OpenCells` at one worker with #2483 header routing falling back to `Cells`, a variant
`low-thread-open-unification` has not tried. Next action: a one-thread i9 cooperative panel
with this driver (ship_reader, ship_open, C2_2483_hdr, U10).
