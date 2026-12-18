# i9 run of claim reused-worker-arena (research only; decides nothing in production): each
# worker decoding every block into one reused, pre-touched output arena against the same driver
# writing each block into fresh memory, and the shipped routes, on Wikidata x4 at 1, 4, 7 and
# 10 workers unpinned, default and 32-byte branch-aligned builds; wall, CPU, faults, LLC misses
# and memory-controller bytes per repeat call. Rule frozen in
# research/explorations/reused-worker-arena/i9/README.md.
#   just submit bench-reused-worker-arena-i9
bench-reused-worker-arena-i9:
    bash research/explorations/reused-worker-arena/i9/run.sh
