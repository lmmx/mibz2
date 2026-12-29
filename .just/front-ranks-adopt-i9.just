# Registered i9 acceptance run for `front-ranks` as a default: this commit's default build against
# the same source less that feature, decode_parallel, fresh output, 10 and 20 unrestricted threads.
# Rule and predictions: research/composition-probes/program-retained-ranks/adopt/README.md. expect=45m.
#   just submit bench-front-ranks-adopt-i9
bench-front-ranks-adopt-i9 ROUNDS="12":
    bash research/composition-probes/program-retained-ranks/adopt/run.sh "{{ROUNDS}}"

validate-bench-front-ranks-adopt-i9:
    bash research/composition-probes/program-retained-ranks/adopt/run.sh 12 validate
