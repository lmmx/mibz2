claim: decoder-composition--oracle-crossing-2x2
by: claude-code
outcome: done
evidence: receipts/bench-oracle-crossing-2x2/20261206T231241Z-8133626c253d/ (origin/evidence 1cac106f, bundle SHA-256 f670248f…7b615); research/composition-probes/oracle-crossing-2x2/README.md (Readback), findings.tsv, score-20261206T231241Z-8133626c253d.json

**What was asked:** read back the frozen oracle-crossing 2x2 run.
**What I found:** VALID (i9, 12 rounds, 257 s; vendored control 1.004, temperatures matched, SC 107.50 ms vs the receipt's 108.71). Nothing crosses 83.88 ms. With S and C ideal: codes and segment order 96.12 ms (-10.3%, 48% of the gap); destination spans 104.32 ms (-2.6%, 14%); both 102.76 ms (-3.0%, interval spans 1, very noisy); ideal MTF/RLE2 89.21 ms (-15.4%, 77%). Code IDs alone were not tested (owner relabel, applied here).
**What changed:** readback section, findings.tsv and the scored JSON in the probe; scorer labels "codes and segment order"; the queue row is retired now that the bundle is read.
**What's next:** whether ideal MTF/RLE2 and codes-and-segment-order compose (naive sum 77.8 ms) is already registered and queued as decoder-composition--oracle-crossing-composition (#2621, #2622, `bench-oracle-crossing-composition`); this investigation does not duplicate it. Removing the stitch with free spans buys only 2.6% here, which bounds the paid M2 assembly (adaptive-limit-slab-stitch-open, under its own hold) at this cell unless it also changes RLE1/CRC; its own i9 registration belongs to the workstation-supply lead.
**Caveats:** oracle only, unpinned 10T; a crossing would not have certified the pinned target. The SCab penalty relative to SCa (direct writes into four distant regions) is a hypothesis for counters, not a measured mechanism.
