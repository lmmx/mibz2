# One attempt only under separate workstation authority. Deferred frame storage,
# unchanged base and repaired lazy-pages. See research/composition-probes/frame-demand-i9/REGISTRATION.md.
bench-frame-demand-i9:
    test "$(git rev-parse origin/master:src)" = d5dde8bbe19f628e9aa7d9756bcc86975d3fe31b
    sha256sum -c research/composition-probes/frame-demand-i9/SHA256SUMS
    bash research/composition-probes/frame-demand-i9/run.sh

validate-bench-frame-demand-i9:
    bash research/composition-probes/frame-demand-i9/run.sh validate
