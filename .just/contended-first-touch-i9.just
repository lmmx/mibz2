# Registered i9 measurement of fresh-output first touch at 1 to 10 workers (research only; decides nothing in
# production): shared and separate mappings, fresh and populated pages, no pace and a decode-like pace, the
# public decode_parallel as the in-situ comparison, kernel profile and memory-controller counters.
# Predictions: research/explorations/contended-first-touch/PREDICTIONS.md. expect=45m.
#   just submit bench-contended-first-touch-i9
bench-contended-first-touch-i9:
    bash research/explorations/contended-first-touch/run.sh

validate-bench-contended-first-touch-i9:
    bash research/explorations/contended-first-touch/run.sh validate
