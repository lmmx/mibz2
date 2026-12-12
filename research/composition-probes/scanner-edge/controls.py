"""Exercise the controls without attributing an old result to this pair."""

from copy import deepcopy
from pathlib import Path
import json
import sys

import readback


def main(root, ab):
    v = readback.instrument
    try:
        v["validate"](root, ab, readback.INNER, readback.END)
    except AssertionError:
        pass
    else:
        raise AssertionError("Accepted an unexpected archive at the new pins")
    _, rows, arm = v["validate"](root, ab, v["HERE"], v["SEND"])
    env = json.loads((root / "env.json").read_text())
    readback.route(env, rows)

    def reject(e, r):
        try:
            readback.route(e, r)
        except AssertionError:
            return 1
        raise AssertionError("Accepted incorrect controls")

    bad = deepcopy(env)
    bad["core_cpus"][9] = "9,18"
    total = reject(bad, rows)
    for width in (8, 10):
        for k in ("mibz2", arm):
            row = next(z for z in rows if z["threads"] == width and z["arm"] == k)
            for field, value in (("cpu", 18), ("cpu_s", 0), ("owner", "child"),
                                 ("overlap", width != 10), ("decoder_cpus", "all"), ("auto", False)):
                modified = deepcopy(row)
                modified["held_spinner"][field] = value
                total += reject(env, [modified])
            for field, value in (("observed_threads", "mibz2-scan mibz2-read"), ("cpus", "all")):
                modified = deepcopy(row)
                modified[field] = value
                total += reject(env, [modified])
    assert total == 33
    verdict = readback.verdict
    assert verdict("1.01 [1.000, 1.050]") == verdict("1.06 [1.050, 1.100]") == "unresolved"
    assert verdict("1.01 [1.000, 1.049]").startswith("rejects")
    assert verdict("1.11 [1.051, 1.124]").startswith("supports")
    print(total, "mutations rejected, wrong pins rejected, cut and adjacent cases passed")


if __name__ == "__main__":
    assert __debug__
    main(Path(sys.argv[1]), sys.argv[2])
