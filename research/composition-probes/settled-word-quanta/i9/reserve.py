"""F14b. Fresh and serial-vector sensitivity. No decoding or timers."""

import json
import subprocess
from statistics import median

from assemble import HERE, REPO, RUST, read
from control import rows
from direct import check_name
from group_work import table
from lab import HOME
from pool_bytes import ACTIONS, BUFFERS, PAD, WORKERS, per_program


def check():
    assert "commit-hash: " + RUST in read("rustc", "-Vv")
    binary = HOME / "sq-reserve"
    subprocess.run(
        ["rustc", "--edition=2021", HERE / "reserve.rs", "-o", binary], check=True, cwd=REPO
    )
    reference = rows()
    trial = table(HOME / check_name("FIUW8", "aot", "D") / "wikidata.tsv")
    cases = []
    for old, item in zip(reference, trial, strict=True):
        memory = per_program(item, old)
        if memory is None:
            continue
        assert item["direct_seal"] and not (item.get("late_dense") or item.get("retry"))
        assert old["bytes"] > 65536
        n = item["raw_words"] + old["edit_words"]
        m = n + memory["extra_dictionary"] // 17
        cases.append((item["i"], n, m, memory["heads"] // 130))
    data = "".join(" ".join(map(str, r)) + "\n" for r in cases)
    output = subprocess.check_output([binary], input=data, text=True)
    sizes = [list(map(int, row.split())) for row in output.splitlines()]
    assert [r[0] for r in sizes] == [r[0] for r in cases]
    result = dict(
        programs=len(sizes),
        max_head_bytes=130 * max(r[3] for r in cases),
        source=RUST,
        excludes="common tape, cold rollback, vector headers and allocator rounding",
    )
    for off, case in [(1, "fresh"), (5, "serial")]:
        v = [r[off : off + 4] for r in sizes]
        excess = [a[3] - a[1] for a in v]
        # A per-buffer maximum may combine the largest slot capacity
        # with the largest head allocation from another block.
        peak = max(a[2] for a in v) * 17 + 34832 - min(a[1] for a in v)
        bounds = (
            (peak + PAD) * (BUFFERS + WORKERS)
            + result["max_head_bytes"] * BUFFERS
            + ACTIONS * WORKERS
        )
        result[case] = dict(
            stock_capacity=max(a[0] for a in v),
            direct_capacity=max(a[2] for a in v),
            median_added=median(excess),
            peak_added=max(excess),
            pool_projection=bounds,
        )
    return result


if __name__ == "__main__":
    print(json.dumps(check(), indent=2, sort_keys=True))
