# Two registered i9 comparisons from the multicore swarm (research only). Grids, predictions and rules:
# research/composition-probes/idle-smt-finish/PREDICTIONS.md.

# The ten-worker question: one scope for scan and decode with sixteen Open places (life.patch), and a 16 KiB
# emit tile (tile16.patch), as a 2 x 2 against master. decode_parallel, fresh output, 10 unrestricted
# threads, Wikidata x4 in two code layouts with seven guards. expect=80m.
#   just submit bench-direct-lifecycle-i9
bench-direct-lifecycle-i9:
    bash research/composition-probes/idle-smt-finish/run.sh lifecycle

validate-bench-direct-lifecycle-i9:
    bash research/composition-probes/idle-smt-finish/run.sh lifecycle validate

# The high-thread-count question: 8 or 10 finishers on the idle second CPUs, pinned and not, against
# decode_parallel at 20 threads, with affinity and contention controls. Never a ten-worker result. expect=35m.
# Not queued: on 27 December the owner chose the ten-worker test only, because this one's forecast lies below its own bar.
#   just submit bench-idle-smt-finish-i9
bench-idle-smt-finish-i9:
    bash research/composition-probes/idle-smt-finish/run.sh smt

validate-bench-idle-smt-finish-i9:
    bash research/composition-probes/idle-smt-finish/run.sh smt validate
