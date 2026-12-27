# Registered i9 acceptance run for `forward-fallback` as a default: this commit's default build against
# the same source with that feature, on text (its target), Wikidata, a stream of mixed blocks, the
# secondary corpora and, reported apart, English Wikipedia. It replaces #4102's bench-front-hist-psi-i9
# and #4077's bench-forward-psi-i9. Rule and predictions:
# research/composition-probes/fallback-forward-table-cost/adopt/README.md. expect=45m.
#   just submit bench-forward-fallback-adopt-i9
bench-forward-fallback-adopt-i9 ROUNDS="12":
    bash research/composition-probes/fallback-forward-table-cost/adopt/run.sh "{{ROUNDS}}"

validate-bench-forward-fallback-adopt-i9:
    bash research/composition-probes/fallback-forward-table-cost/adopt/run.sh 12 validate
