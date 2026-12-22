# Three-arm output-page provisioning comparison on exact v0.5.35 decode_parallel direct route:
# stock demand-zero vs #3871 block-sized MADV_POPULATE_WRITE vs 128 KiB chunked MADV_POPULATE_WRITE,
# both default and jcc32 builds, 12 balanced rounds on Wikidata x4, distinct-1200, and guards,
# plus separate unmultiplexed Comet Lake RFO/L2 perf stat pass. expect=30m.
# Mechanism evidence only; decides nothing in production.
bench-direct-prefault-128k-i9:
    bash research/composition-probes/direct-prefault-128k-i9/run.sh

validate-bench-direct-prefault-128k-i9:
    bash research/composition-probes/direct-prefault-128k-i9/run.sh validate
