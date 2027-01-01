# What the in-memory pool's threads wait for at ten threads, in 0.5.42 and in #4243's candidate
# (research/explorations/wait-reasons/README.md). Research only: it decides nothing in production.
bench-wait-reasons-i9:
    bash research/explorations/wait-reasons/run.sh

validate-bench-wait-reasons-i9:
    python3 -B research/explorations/wait-reasons/validate.py
