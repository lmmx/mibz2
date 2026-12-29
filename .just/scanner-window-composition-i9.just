# The scanner's in-place input window with and without #3923's whole-block pool, all four
# combinations (research/composition-probes/scanner-window-composition/i9/README.md, claim
# scanner-adaptive-seam-composed); research only (expect=30m).
#   just submit bench-scanner-window-composition-i9
bench-scanner-window-composition-i9:
    bash research/composition-probes/scanner-window-composition/i9/run.sh

validate-bench-scanner-window-composition-i9:
    cd research/composition-probes/scanner-window-composition/i9 && sha256sum --check --quiet registered.sha256
    python3 -B research/composition-probes/scanner-window-composition/i9/validate.py
