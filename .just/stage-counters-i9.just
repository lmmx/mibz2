# Stage hardware counters on the i9 (claim stage-counters-i9, owner direction 18 Dec 2026):
# shipped v0.5.33 decoder (3271d52f660922c0d5d08856b407fa67e069f665) on Wikidata x4 at 1 and 10
# threads (decode, decode_parallel direct, and StreamDecoder separating scanner from workers),
# default and 32-byte-aligned (jcc32) builds, 7 repetitions, runtime PMU discovery for core and
# Top-Down L1/L2 slots plus whole-process unmodified perf stat accounting check; expect=20m.
# Measurement input only; decides nothing in production.
bench-stage-counters-i9:
    bash research/explorations/stage-counters-i9/run.sh
