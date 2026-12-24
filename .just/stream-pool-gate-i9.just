# The whole-block pool over any `Read` with its back halves held while blocks walk, against
# BzReader::parallel over the same file (investigation decoder-composition--stream-source-pool):
# the first run's inputs at six placements; research only (expect=50m).
#   just submit bench-stream-pool-gate-i9
bench-stream-pool-gate-i9:
    bash research/composition-probes/stream-source-pool/gate/run.sh

validate-bench-stream-pool-gate-i9:
    python3 research/composition-probes/stream-source-pool/gate/validate.py
