# Registered i9 comparison of the front that queues Open's retained ranks itself (`front-ranks`,
# off by default) with the same source without it: decode_parallel, fresh output, 10 unrestricted
# threads, default and 32-byte-aligned builds. Rule and predictions:
# research/composition-probes/program-retained-ranks/i9/README.md. expect=45m.
#   just submit bench-front-ranks-i9
bench-front-ranks-i9 ROUNDS="12":
    bash research/composition-probes/program-retained-ranks/i9/run.sh "{{ROUNDS}}"

validate-bench-front-ranks-i9:
    bash research/composition-probes/program-retained-ranks/i9/run.sh 12 validate
