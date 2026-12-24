# The MTF front that writes Open's first pass, on the pooled, streaming and calling-thread routes
# (investigation decoder-composition--settled-front-ranks): #3940's pinned source plus a research
# patch, built apart; one binary with a run-time switch. Exploratory lane, never acceptance
# evidence. expect=35m.
#   just submit bench-settled-front-ranks-i9
bench-settled-front-ranks-i9:
    bash research/composition-probes/settled-front-ranks/i9/run.sh

validate-bench-settled-front-ranks-i9:
    bash research/composition-probes/settled-front-ranks/i9/run.sh validate
