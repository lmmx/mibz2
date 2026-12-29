# Activate under the forward-psi-i9-queue run claim.
bench-forward-psi-i9:
    bash research/composition-probes/forward-psi-lines/i9/run.sh

validate-bench-forward-psi-i9:
    python3 research/composition-probes/forward-psi-lines/i9/cells.py validate
