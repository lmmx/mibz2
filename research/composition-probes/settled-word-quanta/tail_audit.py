"""F25. Recount the selected effects from actual release loops and reconstruct all prices."""

import csv
import json

from page_audit import adjusted, near
from prices import EFF, X1, R, prices

SAVE = R / "f25"


def read(path):
    return json.loads((R / path).read_bytes())


def recount(l, split):
    events = read(f"f24/{split}.json")
    routes = read(f"f21/routes-{split}.json")[l]
    ref = read("f17/routes.json")[l]["Offset"]
    assert ref["binary"] == routes["binary"]
    ops = dict(t.split(" ", 1) for t in ref["page"])
    control = {}
    for position in range(8):
        for chunks in range(1, 5):
            route = routes["paths"][f"exit{position}/{chunks}/again"]
            run = [ops[x] for x in route["pcs"]]
            i = run.index("cmp QWORD PTR [rsp+0x30],r12")
            assert run[i + 1].startswith("jbe ")
            assert run[i + 2 : i + 4] == ["lea r10d,[rbx+0x3f]", "and r10d,0xffffffc0"]
            assert run[i + 6 : i + 9] == [
                "shl r12d,0x4",
                "mov rcx,QWORD PTR [rsp+0x28]",
                "mov ecx,DWORD PTR [rcx+r12*1]",
            ]
            a = run.index("lea r15,[rbx-0x41]")
            b = run.index("mov r14,QWORD PTR [rsp+0x18]", a)
            extra = run[a:b]
            data = [op for op in extra if "YMMWORD PTR" in op]
            assert len(data) == 4 * chunks
            count = len(extra) - len(data)
            assert count == control.setdefault(chunks, count)
    assert control[4] - control[2] == 4
    m = k = u = 0
    for lines, times in events["chunks"].items():
        n = int(lines)
        if n <= 4:
            c = control[n]
        else:
            b = 3 if n % 2 else 4
            c = control[b] + (n - b) // 2 * (control[4] - control[2])
        m += times
        k += times * n
        u += times * c
    blocks = events["blocks"]
    heads = sum(b["heads"] for b in blocks)
    seeds = sum(b["ready"] for b in blocks)
    assert m == sum(b["marked"] for b in blocks)
    assert k == sum(b["lines"] for b in blocks)
    return m, k, u, heads, seeds


def verify():
    table = list(csv.DictReader((SAVE / "rank.tsv").open(), delimiter="\t"))
    chosen = read("f25/choice.json")
    d = read("f25/prices.json")
    control = read("f18/control-train.json")
    assert len(table) == len(d["D"]) == len(d["J"]) == 61
    gains = {}
    for l, variants in d.items():
        m, k, u, b, a = recount(l, "train")
        ctrl = control[l]
        old = ctrl["cells"]["Offset"]
        q = prices(l)
        s = X1 / ctrl["output"] / 1e6
        at = old["removed"] - old["added"]
        for row in table:
            tag = row["id"]
            detail = variants[tag]
            raw = detail["raw"]
            full = sum(raw["old"].values())
            setup = sum(raw["producer"].values())
            now = sum(raw["consumer"].values())
            assert min(full, setup, now, raw["missed"], raw["metadata"], raw["payload"]) >= 0
            assert setup == raw["setup"] and full - now == raw["fast"]
            potential = full * q["issue"]
            cost = (
                (now + setup) * q["issue"]
                + raw["payload"] * q["copy"]
                + raw["metadata"] * q["hot"]
                + 0.6 * raw["missed"] * q["miss"]
            )
            net = at + s * (0.85 * potential - cost)
            increment = adjusted(net) - adjusted(at)
            for key, value in dict(
                delta=increment,
                total=adjusted(net),
                free_ms=0.4 * EFF * s * potential,
                high=adjusted(net - 0.4 * s * raw["missed"] * q["miss"]) - adjusted(at),
                alignment=adjusted(net + 0.25 * q["clk"] * s * raw["split"]) - adjusted(at),
                stress=adjusted(
                    0.9 * (old["removed"] + 0.85 * potential * s) - 1.25 * (old["added"] + s * cost)
                ),
            ).items():
                near(detail[key], value, 1e-10)
            near(detail["cost"]["added"], s * cost, 1e-10)
            for field, amount in (
                ("free_ms", detail["free_ms"]),
                ("paid_x1_ms", s * cost),
                (l, increment),
                (l + "_total", adjusted(net)),
            ):
                near(float(row[field]), amount, 5.2e-10)
            gains.setdefault(tag, []).append(increment)
            if tag in chosen.values():
                field = "D32Q" in tag
                loop = "S64" in tag
                assert field or loop
                assert full == 7 * m * field + 4147000 * loop
                assert now == 2 * m * field + (7 * m + 3 * k) * loop
                assert setup == field * (2 * b + 2 * a)
                assert raw["metadata"] == field * 6 * b
                assert u >= 4147000
                assert raw["payload"] == raw["missed"] == 0
        print(
            l,
            "actions",
            m,
            "64 B spans",
            k,
            "control issue slots",
            u,
            "conservative charge",
            variants["S64"]["raw"]["old"]["loop control"],
        )

    def order(row):
        tag = row["id"]
        return -min(gains[tag]), int(row["peak_extra_B"]), d["D"][tag]["complexity"], tag

    assert table == sorted(table, key=order)
    for family in ("loop", "field", "both"):
        label = chosen[family]
        assert label == next(
            r["id"] for r in table if r["family"] == family and r["allowed"] == "1"
        )
        assert min(gains[label]) > 0
    assert chosen["both"] == chosen["field"] + "_" + chosen["loop"]
    assert all(min(gains[chosen["both"]]) > max(gains[chosen[k]]) for k in ("field", "loop"))
    assert {r["id"] for r in table if r["action"] == "build"} == set(chosen.values())
    print(
        "61 offers, both layouts, issue and byte charges, sensitivities and three ranks reproduced."
    )
    for tag in chosen.values():
        print(tag, "%.9f" % min(gains[tag]))


if __name__ == "__main__":
    verify()
