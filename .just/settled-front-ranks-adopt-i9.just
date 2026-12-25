# Registered i9 acceptance run for `settled-ranks` as a default: this commit's default build against
# the same source with that feature, on the release-scaling contract (BzReader over a file, Wikidata
# x1, 1 to 20 threads, one CPU a core), with x4, distinct blocks and guards.
# Rule and predictions: research/composition-probes/settled-front-ranks/adopt/README.md. expect=90m.
#   just submit bench-settled-front-ranks-adopt-i9
bench-settled-front-ranks-adopt-i9 ROUNDS="10":
    bash research/composition-probes/settled-front-ranks/adopt/run.sh "{{ROUNDS}}"

validate-bench-settled-front-ranks-adopt-i9:
    bash research/composition-probes/settled-front-ranks/adopt/run.sh 10 validate
