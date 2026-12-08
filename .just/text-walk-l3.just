# Frozen i9 diagnostic (fallback-walk-footprint, question 1): text's extra worker cycles at k = 8
# on 10 pinned cores against 8, scored as L3-miss stall time, with a k = 6 control; one regime,
# about 5 min (docs/journal/2026-11-30-text-walk-l3/registration.md). Decides nothing in production.
bench-text-walk-l3:
    bash bench/text-walk-l3.sh
