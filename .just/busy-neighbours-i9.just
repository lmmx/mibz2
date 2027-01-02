# Whether the in-memory reader's dearer work at ten threads comes from busy neighbours or from its own path
# (research/explorations/busy-neighbours/README.md). Research only: it decides nothing in production.
bench-busy-neighbours-i9:
    bash research/explorations/busy-neighbours/run.sh

validate-bench-busy-neighbours-i9:
    python3 -B research/explorations/busy-neighbours/validate.py
