"""Run the same planner on all 29 designs with the measured split-worker anchor."""

from pathlib import Path
from contextlib import redirect_stdout
import argparse
import csv
import io
import json
import re
import sys

from primitive import costs

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from anchor import measured  # noqa: E402
from observe import reconcile  # noqa: E402
from price import BASE, C, MODE, PATH, ROWS, Screen  # noqa: E402
from table import NOTE, read  # noqa: E402

OUT = HERE / "results"
PRECEDENTS = {"I1", "I2", "I3", "P1", "R2"}


def offers(screen, x, unit):
    """Debit the changed producers, guards and remaining work at the new boundaries."""
    s = screen
    p = s.op
    tick = 1 / 4.89
    issue = tick / 4
    blocks = len(ROWS)
    hot = p("seq_read_l1l2_byte")
    saved = x["outer"] + x["slow"] - x["hint_outer"] - x["hint_slow"]
    s.offer(
        "P4",
        saved,
        {"pass1": saved * p("branch_miss")},
        {
            "capture offset and pack two fields": x["snap_capture"] * 6 * issue,
            "unpack, reconstruct rank and update last cut": x["snap_usable"] * (6 * issue + tick),
            "sixteen ordinals and guard": blocks * (64 * p("pass1_out_zero_byte") + tick),
            "cut available": x["hint_outer"] * issue,
            "load and apply": x["jumps"] * (4 * hot + tick),
        },
        {"pass1": saved * tick},
    )
    tests = x["tested"] + x["second"]
    s.offer(
        "I4",
        tests,
        {"elimination": tests * tick},
        {
            "reserve zero tape offset": blocks * (tick + hot),
            "atom rebasing": blocks * 256 * issue,
            "OR and combined comparison": x["tested"] * (issue + tick),
            "biased end address, second store and length": x["both"] * 3 * issue,
            "cold operand decoding and result": x["cold"] * 3 * issue,
            "seal lengths": C["contacts"] * issue,
        },
    )
    pass1 = s.cpu["pass1"] / C["thin"]
    s.offer(
        "W4",
        x["ramp_rows"],
        {"pass1": x["ramp_records"] * pass1, "wiring": x["ramp_rows"] * s.row},
        {
            "first test and update last": x["queued"] * (tick + issue),
            "save first": x["queues"] * tick,
            "bucket endpoint test": x["queues"] * 2 * issue,
            "pass 1 and band guards": (x["queued"] + C["bands"]) * issue,
            "ramp setup and generation": x["ramps"] * tick + x["ramp_rows"] * issue,
            "primary guard": blocks * tick,
        },
    )
    n = x["claimed"]
    s.offer(
        "V5",
        n,
        {"chase_or_walk": n * (p("rand_hop_mlp_open_l3") + tick)},
        {
            "prepare reciprocal and state": blocks * (8 * tick + 96 * p("pass1_out_zero_byte")),
            "singleton predicate": C["bands"] * issue,
            "multiply, shift and check window": x["singletons"] * (tick + 2 * issue),
            "publish state and position": n * 2 * tick,
            "test and recover anchor id": blocks * 96 * (4 * hot + tick + 3 * issue),
            "lower bounds for unfilled windows": x["remaining"] * 3 * issue,
        },
        {"chase_or_walk": n * (s.rates["chase_or_walk"] + tick)},
    )

    # Failed pairs perform the identical old updates. Charge all attempted handoffs.
    def histogram(prefix):
        return sum(x[f"{prefix}{i}"] * unit[i] for i in range(1, 65))

    s.offer(
        "R4",
        x["combined"],
        {"spell_settle": histogram("old")},
        {
            "remaining table update": histogram("fresh"),
            "promoted vector": x["promoted"] * 64 * p("settle_l1_byte"),
            "pair and eligibility": C["tiles"] * (tick + issue),
            "store offset, recover state and splice": x["pending"] * (2 * tick + 3 * issue),
            "flush before refusal": (x["pending"] - x["combined"]) * tick,
        },
    )
    return s.data


def all_rows():
    """Rebuild every old result from the same paid terms. Do not use treatment outcomes."""
    with redirect_stdout(sys.stderr):
        reconcile((OUT / "counts.tsv").read_text())
    rows = [r for r in read(OUT / "counts.tsv") if int(r["m"])]
    assert len(rows) == 233
    x = {k: sum(int(r[k]) for r in rows) for k in rows[0]}
    assert all(x[k] == v for k, v in C.items())
    anchors = measured()
    frozen = json.loads((PATH / "priced.json").read_text())
    trials = {}
    prev = None
    for b in BASE:
        s = Screen(b)
        s.anchor = anchors[b]
        old = s.run()
        target = frozen[b + "_base"]["rows"]
        assert old.keys() == target.keys()
        for k, v in old.items():
            for t in ("free_ns", "charged_ns", "removed_ns", "opportunities"):
                assert v[t] == target[k][t], (b, k, t)
            assert abs(v["saving_ms"] - target[k]["saving_ms"]) < 1e-8
        local, digests = costs((OUT / f"primitive-{b}.tsv").read_text())
        assert prev is None or digests == prev
        prev = digests
        scale = s.fit["scales"][0]
        unit = {k: v * scale for k, v in local.items()}
        data = offers(s, x, unit)
        assert len(data) == 29
        for oldrow in read(PATH / "anchored.tsv"):
            assert abs(data[oldrow["id"]]["wall_ms"] - float(oldrow[b + "_ms"])) < 0.00000051
        trials[b] = dict(
            mode=MODE, stack_ms=s.stack, split_ms=s.anchor, scale=scale, crc_ns=unit, rows=data
        )
    return trials


def tabulate(trials):
    """Retain the five prior-art controls and show the focused order alongside."""
    desc = {r["id"]: r for r in read(HERE.parent / "decisions.tsv") + read(HERE / "decisions.tsv")}
    refs = (HERE.parent / "sources/precedents.md").read_text()
    status = dict(
        re.findall(r"^\| ([A-Z]\d) \| (?:\d+ \| )?(New|Related|Repeat) \|", refs, flags=re.M)
    )
    default = trials["default"]["rows"]
    assert set(default) == set(status) == set(desc)
    assert sum(status[k] == "New" for k in status if k not in PRECEDENTS) == 17
    order = sorted(default, key=lambda k: (default[k]["wall_ms"], k))
    assert order[:2] == ["W1", "R1"]
    focus = 0
    rows = []
    for i, key in enumerate(order, 1):
        a = default[key]
        b = trials["jcc32"]["rows"][key]
        focus += key not in PRECEDENTS
        assert not (a["ceiling_ms"] >= 1 and a["pct"] <= -1 and b["pct"] < 0)
        rows.append(
            dict(
                rank=i,
                focus=focus if key not in PRECEDENTS else "",
                id=key,
                history=status[key],
                mechanism=desc[key]["mechanism"],
                opportunities=a["opportunities"],
                unit=desc[key]["unit"],
                ceiling_ms=a["ceiling_ms"],
                removed_core_ms=a["removed_ms"],
                added_core_ms=a["added_ms"],
                wall_ms=a["wall_ms"],
                jcc32_ms=b["wall_ms"],
                pct=a["pct"],
                verdict="STOP",
                reason={
                    "W1": "Variable exits still cost 2.07 core-ms. First diagnostic.",
                    "W2": "3,478,547 padded rows, ordinal stores and reordering leave 0.42%.",
                    "R1": "Tickets and seams consume the saving. Second diagnostic.",
                }.get(key, desc[key]["reason"]),
            )
        )
    assert focus == 24
    return rows


def table(rows):
    """Markdown in the journal must match the executable ranking."""
    yield "| All / 24 | Design | History | Count ×1 | Free Δ ms | Removed / added core-ms | Default ms | JCC32 ms | Paper decision and reason |"
    yield "|---:|---|---|---:|---:|---:|---:|---:|---|"
    for r in rows:
        key = r["id"]
        reason = r["reason"]
        ceil = r["ceiling_ms"]
        bound = f"{ceil:.4f}" if not ceil or ceil >= 0.0001 else "<0.0001"
        yield (
            f"| {r['rank']} / {r['focus'] or '—'} | **{key}** {r['mechanism']} | {r['history']} | "
            f"{r['opportunities']:,} {r['unit']} | {bound} | {r['removed_core_ms']:.4f} / {r['added_core_ms']:.4f} | "
            f"{r['wall_ms']:.4f} | {r['jcc32_ms']:.4f} | {r['verdict']} · {reason} |"
        )


def store(check):
    """Generate the two source tables and optionally compare to the published record."""
    trials = all_rows()
    rows = tabulate(trials)
    buf = io.StringIO()
    w = csv.DictWriter(buf, list(rows[0]), delimiter="\t", lineterminator="\n")
    w.writeheader()
    w.writerows(
        [{k: f"{v:.9f}" if isinstance(v, float) else v for k, v in r.items()} for r in rows]
    )
    for name, body in (
        ("ledger.json", json.dumps(trials, sort_keys=True, indent=2) + "\n"),
        ("ranking.tsv", buf.getvalue()),
    ):
        if check:
            assert (OUT / name).read_text() == body
        else:
            (OUT / name).write_text(body)
    text = "\n".join(table(rows))
    if check:
        assert NOTE.read_text().count(text) == 1
    else:
        print(text)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--check", action="store_true")
    store(cli.parse_args().check)
