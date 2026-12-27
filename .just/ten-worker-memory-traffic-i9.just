# Registered i9 comparison: the page tape kept apart from the shared buffers (a2.patch) against the
# master it applies to, public decode_parallel, fresh output, 10 unrestricted threads, Wikidata x4 in
# two code layouts with seven guards; and the memory-controller traffic of both and of v0.5.38.
# Rule and predictions: research/composition-probes/ten-worker-memory-traffic/PREDICTIONS.md. expect=75m.
#   just submit bench-ten-worker-memory-traffic-i9
bench-ten-worker-memory-traffic-i9:
    bash research/composition-probes/ten-worker-memory-traffic/run.sh

validate-bench-ten-worker-memory-traffic-i9:
    bash research/composition-probes/ten-worker-memory-traffic/run.sh validate
