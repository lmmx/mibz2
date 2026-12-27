# BzReader::parallel with the whole-block pool (investigation decoder-composition--stream-source-pool)
# against its merge base on the release-scaling contract, then the inputs, counts and placements
# that contract lacks (expect=110m).
#   just submit bench-stream-dispatch-i9
bench-stream-dispatch-i9:
    bash research/composition-probes/stream-source-pool/dispatch/run.sh

validate-bench-stream-dispatch-i9:
    python3 research/composition-probes/stream-source-pool/dispatch/validate.py
