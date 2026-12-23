# i9 run of the recorded-distillate projectors (claim cache-distillate, research only): LLC misses
# per output byte of Open's worker decode at v0.5.9 and v0.5.10 (1, 6, 7 workers), L3 latency
# against 1-10 busy cores, and the settled walk timed at 1 and 10 workers, each in a default and a
# 32-byte branch-aligned build; about 12 min. Predictions frozen at 05c92d65, rule in
# research/distillate/i9/README.md. Decides nothing in production.
bench-distillate-i9:
    bash research/distillate/i9/run.sh
