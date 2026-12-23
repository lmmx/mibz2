# The whole-block pool over any `Read` against BzReader::parallel, both reading a file
# (investigation decoder-composition--stream-source-pool): Wikidata x4 and 1,200 distinct
# blocks at six placements, four guards, default and jcc32 builds; research only (expect=45m).
#   just submit bench-stream-source-pool-i9
bench-stream-source-pool-i9:
    bash research/composition-probes/stream-source-pool/run.sh

validate-bench-stream-source-pool-i9:
    python3 research/composition-probes/stream-source-pool/validate.py
