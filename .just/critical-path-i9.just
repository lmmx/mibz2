# The critical-path model's frozen predictions against the i9 (research/explorations/critical-path-model/README.md):
# walls of three unseen files at 1 to 20 workers, slowed roles, co-running copies and time off the processor.
# Research only: it decides nothing in production.
bench-critical-path-i9:
    bash research/explorations/critical-path-model/i9/run.sh

validate-bench-critical-path-i9:
    python3 -B research/explorations/critical-path-model/i9/validate.py
