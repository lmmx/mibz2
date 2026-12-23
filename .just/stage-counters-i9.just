# Stage hardware counters on the i9 (claim stage-counters-i9, owner direction 18 Dec 2026):
# shipped v0.5.33 decoder (3271d52f660922c0d5d08856b407fa67e069f665) on Wikidata x4 at 1 and 10
# threads (decode, decode_parallel direct, and StreamDecoder separating scanner from workers),
# default and 32-byte-aligned (jcc32) builds, 7 repetitions, runtime PMU discovery for core and
# Top-Down L1/L2 slots plus whole-process unmodified perf stat accounting check; expect=20m.
# Measurement input only; decides nothing in production.
bench-stage-counters-i9:
    bash research/explorations/stage-counters-i9/run.sh

# Output pages by first touch against pages requested a block at a time, decode_parallel's direct
# route at 10 unrestricted threads (claim whole-output-provisioning; registration, rule and
# predictions research/whole-output-provisioning/r2/README.md). One binary, one switch. Replaces
# #3709's bench-direct-prefault-i9, whose pin predates 0.5.35's direct route. expect=20m.
# Mechanism evidence only; decides nothing in production.
bench-direct-prefault-r2-i9:
    bash research/whole-output-provisioning/r2/run.sh

validate-bench-direct-prefault-r2-i9:
    bash research/whole-output-provisioning/r2/run.sh validate

# decode_parallel's direct route with the output buffer, the scratch or the threads kept between
# calls, each alone, and different files in sequence into a buffer that grows; first and later
# calls apart, 10 unrestricted threads (claim whole-output-provisioning; registration, rule and
# predictions research/whole-output-provisioning/r3/README.md). Mechanism evidence only; decides
# nothing in production.
bench-output-reuse-i9:
    bash research/whole-output-provisioning/r3/run.sh

validate-bench-output-reuse-i9:
    bash research/whole-output-provisioning/r3/run.sh validate

# decode_parallel's direct route with retained ranks serving the deferred tour, and with one work
# buffer passed between stages; 10 unrestricted threads, fresh output (investigation
# decoder-composition--direct-output-residency; registration, rule and predictions
# research/composition-probes/direct-output-residency/i9/README.md). expect=20m.
# Mechanism evidence only; decides nothing in production.
bench-output-residency-i9:
    bash research/composition-probes/direct-output-residency/i9/run.sh

validate-bench-output-residency-i9:
    bash research/composition-probes/direct-output-residency/i9/run.sh validate
