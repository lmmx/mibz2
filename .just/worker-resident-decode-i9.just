# i9 run of claim worker-resident-decode (research only; decides nothing in production): the
# feature-gated prototype on prototype/worker-resident-decode, resident decode feeding a
# per-block consumer against decode_parallel then the same consumer, Wikidata x4 at 1/4/7/10
# workers unpinned, default and jcc32 builds. Rule frozen in
# research/explorations/worker-resident-decode/i9/README.md.
#   just submit bench-worker-resident-decode-i9
bench-worker-resident-decode-i9:
    bash research/explorations/worker-resident-decode/i9/run.sh
