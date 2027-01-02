# Whether a decode beside other busy cores pays for lost cache space or for memory traffic
# (research/explorations/cache-or-traffic/README.md). Research only: it decides nothing in production.
bench-cache-or-traffic-i9:
    bash research/explorations/cache-or-traffic/run.sh

validate-bench-cache-or-traffic-i9:
    python3 -B research/explorations/cache-or-traffic/validate.py
