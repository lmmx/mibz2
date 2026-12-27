# BzReader::parallel with the whole-block pool, on shared cores and on one CPU a core, and text left to
# the stream decoder's own reader (investigation decoder-composition--stream-source-pool), against its merge
# base on the release-scaling contract, then the inputs, counts and placements that contract lacks (expect=110m).
#   just submit bench-stream-placement-i9
bench-stream-placement-i9:
    bash research/composition-probes/stream-source-pool/placement/run.sh

validate-bench-stream-placement-i9:
    python3 research/composition-probes/stream-source-pool/placement/validate.py
