# Frozen i9 diagnostic (fallback-walk-footprint, question 3): text's added memory stall at k = 8
# on 10 pinned cores against 8, split into snoop hits (cross-core transfers) and L2-miss latency at
# the same traffic (shared L3/ring contention), with a k = 6 control; one regime, about 10 min
# (docs/journal/2026-11-30-text-walk-snoop/registration.md). Decides nothing in production.
bench-text-walk-snoop:
    bash bench/text-walk-snoop.sh
