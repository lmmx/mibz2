# Registered i9 comparison: master, the shared 2 KiB frame pool and the smaller lazy-page change of
# #3987, public decode_parallel, fresh output, 10 unrestricted threads. Memory reads and page faults
# come first and stop it unless the pool reads at least 90 MB less; then Wikidata x4 in two code
# layouts with eight guards. Rule and forecast:
# research/composition-probes/frame-pool-i9/REGISTRATION.md. expect=30m.
#   just submit bench-frame-pool-i9
bench-frame-pool-i9:
    bash research/composition-probes/frame-pool-i9/run.sh

validate-bench-frame-pool-i9:
    bash research/composition-probes/frame-pool-i9/run.sh validate
