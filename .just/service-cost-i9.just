# Whether processor time measured on some files gives other files' (research/explorations/service-cost-transfer/README.md):
# ten files, three contracts, 1 to 20 threads, with three files predicted before they are timed.
# Research only: it decides nothing in production.
bench-service-cost-i9:
    bash research/explorations/service-cost-transfer/run.sh

validate-bench-service-cost-i9:
    python3 -B research/explorations/service-cost-transfer/validate.py
