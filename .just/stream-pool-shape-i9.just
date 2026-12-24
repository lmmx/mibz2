# The whole-block pool over any `Read`, working as the stream decoder does while blocks walk, against
# BzReader::parallel over the same file (investigation decoder-composition--stream-source-pool):
# the first run's inputs at four placements; research only (expect=30m).
#   just submit bench-stream-pool-shape-i9
bench-stream-pool-shape-i9:
    bash research/composition-probes/stream-source-pool/shape/run.sh

validate-bench-stream-pool-shape-i9:
    python3 research/composition-probes/stream-source-pool/shape/validate.py
