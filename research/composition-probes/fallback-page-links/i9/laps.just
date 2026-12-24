# Register in .just/ and import from Justfile under fallback-laps-i9-queue.
bench-fallback-laps-i9:
    bash research/composition-probes/fallback-page-links/i9/run.sh

validate-bench-fallback-laps-i9:
    python3 research/composition-probes/fallback-page-links/i9/pressure.py validate
