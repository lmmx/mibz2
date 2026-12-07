#!/usr/bin/env python3
"""Prospective finite-zero counter preflight; never reclassifies an old run."""

import argparse
import json
from pathlib import Path


def problems(facts, probe_row):
    """Check the existing strict contract before its measured batch starts.

    Caller must authenticate the collector, pin inputs and apply remaining machine,
    output, timing and concurrency checks. A positive result is counter compatibility
    only, not proof of run validity. The row is from an untimed validation invocation.
    """
    errors = []
    if not isinstance(facts, dict) or facts.get("facts") != "ab env --facts/1":
        return ["require the structured effective-hierarchy facts schema"]
    quota = facts.get("cpu_quota")
    if not (
        isinstance(quota, dict)
        and quota.get("state") == "unlimited"
        and "cpus" in quota
        and quota["cpus"] is None
        and quota.get("hierarchy") in ("v1", "v2")
        and isinstance(quota.get("levels"), list)
        and quota["levels"]
        and all(isinstance(x, str) and x.startswith("/") for x in quota["levels"])
        and "why" in quota
        and quota["why"] is None
    ):
        errors.append("effective unlimited quota is not established")
    if facts.get("throttling") is not True:
        errors.append("required throttling counter unavailable; do not start timed batch")
    if not isinstance(probe_row, dict):
        return errors + ["require an untimed validation row from the same collector"]
    for key in ("throttled_n", "throttled_ms"):
        value = probe_row.get(key)
        if type(value) not in (int, float) or value != 0:
            errors.append(f"{key} must be measured finite zero; unavailable is not zero")
    return errors


def main():
    """Check a prospective facts/untimed-row pair without launching work."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("facts", type=Path)
    parser.add_argument("probe_row", type=Path)
    args = parser.parse_args()
    errors = problems(json.loads(args.facts.read_text()), json.loads(args.probe_row.read_text()))
    print(json.dumps({"counter_compatible": not errors, "problems": errors}, indent=2))
    raise SystemExit(bool(errors))


if __name__ == "__main__":
    main()
