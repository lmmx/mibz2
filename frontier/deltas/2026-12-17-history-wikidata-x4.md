claim: history-wikidata-x4
by: codex
outcome: done
verdict: compatible released evidence recovered
evidence: [unrestricted](2026-12-16-release-0-5-31-x4-unrestricted.md), [replication](2026-12-16-release-0-5-31-x4-replicate.md), [pinned sweep](2026-12-16-release-0-5-31-x4-readback.md), [0.5.32](2026-12-17-release-0-5-32-x4-released.md), bench/release-decode-parallel-x4/

# Released whole-output Wikidata ×4 History

The recipe has five attempts on the evidence branch: four successful released-tag comparisons and one candidate comparison. The four archives match their receipts and SHA-256 sidecars and have complete paired API samples with the expected output size and hash. Their tags match the queued commit pins and build paths. Only the three unrestricted runs are combined for the default scaling curves. The legacy pinned sweep keeps its own 4, 10 and 20 requested-thread cells, including its all-CPU 20-thread cell under that run's protocol.

The 0.5.32 medians give 5,222.3 MB/s at ten requested threads and 5,226.8 at twenty. The two 0.5.31 vs 0.5.30 runs remain individually selectable. The combined curves give runs equal weight by taking the median of their API medians. The individual relative plots use ratios paired by round with log-scale 95% intervals. The earlier released whole-output archives under release-scaling contain the single-copy measurement. The candidate and the research arms have separate provenance.

Release recording now takes the receipt-driven recorder with the required released-tag argument and checks the deployed History view. The documentation workflow tests the recorder and the rendered UI and checks the served files against the deployed build. No workstation run, queue, pin or decoder was changed.
