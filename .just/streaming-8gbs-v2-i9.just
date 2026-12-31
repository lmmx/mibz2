# StreamPool v2 on v0.5.42 master (research/composition-probes/streaming-8gbs/i9-v2):
# pinned sources, cooperative plan (6 arms across 10T and 2T), frozen scorer synthetic grids
# (including text last-byte latency and pattern at 2T/10T), all four compiled binaries (D and J),
# ab validate run on the exact batch, and real decodes of every registered input. No timing.
validate-bench-streaming-8gbs-v2-i9:
    python3 -B research/composition-probes/streaming-8gbs/i9-v2/validate.py --dry
