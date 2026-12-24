# The whole-block pool or today's stream decoder, chosen from the first block's header, against
# BzReader::parallel over the same file (investigation decoder-composition--stream-source-pool):
# the first run's inputs at four placements; research only (expect=35m).
#   just submit bench-stream-pool-predict-i9
bench-stream-pool-predict-i9:
    bash research/composition-probes/stream-source-pool/predict/run.sh

validate-bench-stream-pool-predict-i9:
    python3 research/composition-probes/stream-source-pool/predict/validate.py
