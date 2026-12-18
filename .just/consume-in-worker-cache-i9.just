# i9 run of claim consume-in-worker-cache (research only): a per-block consumer (CRC-32C hash,
# newline index, JSON structural tokeniser) on the worker that decoded the block, against
# decode_parallel then the same consumer, on Wikidata x4 and text x4 at 1/4/7/10 threads, in a
# default and a 32-byte branch-aligned build, exactness first; about 25 min. Rule and predictions
# frozen in research/explorations/consume-in-worker-cache/i9/README.md. Decides nothing in
# production.
bench-consume-in-worker-cache-i9:
    bash research/explorations/consume-in-worker-cache/i9/run.sh
