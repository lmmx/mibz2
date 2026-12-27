# BzReader::parallel with the whole-block pool on shared cores only, and the stream decoder started before
# the verdict (investigation decoder-composition--stream-source-pool), against its merge base on the
# release-scaling contract, then the inputs and counts that contract lacks (expect=110m).
#   just submit bench-stream-shared-i9
bench-stream-shared-i9:
    bash research/composition-probes/stream-source-pool/shared/run.sh

validate-bench-stream-shared-i9:
    python3 research/composition-probes/stream-source-pool/shared/validate.py
