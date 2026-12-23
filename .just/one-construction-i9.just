# v0.5.35 against "one construction a block" and the 0.30 n cap: fresh decode_parallel calls, 10 threads,
# both builds, Wikidata, guardrails, source and JSON
# (research/composition-probes/capture-refusal-reuses-construction/i9/PREDICTIONS.md). expect=30m
bench-one-construction-i9:
    bash research/composition-probes/capture-refusal-reuses-construction/i9/run.sh

validate-bench-one-construction-i9:
    bash research/composition-probes/capture-refusal-reuses-construction/i9/run.sh validate
