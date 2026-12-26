#!/usr/bin/env python3
"""Keep the archived direct, serial and streaming result lifetimes distinct."""

from collections import Counter, defaultdict
from statistics import mean

import barrier
import context_time
from context_time import H, ledger

DIRECT, SERIAL, STREAM = "10t_direct", "1t", "10t_stream"
ROLES = {
    DIRECT: {"main": 1, "worker": 18},
    SERIAL: {"main": 1},
    STREAM: {"scanner": 1, "worker": 8, "feeder": 1, "reader": 1},
}
FINAL = {"spelling", "spell_settle", "rle1", "crc"}
KEYS = ("wall", "active", "B", "final", "M", "O", "cal", "floor")


def source():
    """Verify publication and collection relative to the timer and the role guards."""
    context_time.source()
    driver = ledger.blob(barrier.PIN, H + "stage_counters.rs").decode()
    patch = ledger.blob(barrier.PIN, H + "patch.py").decode()
    pos = 0
    for marker in (
        "fn run_stream_10t(",
        "StreamDecoder::new(10, 4 * 10, Kernels::detect())",
        "if keep_bytes { Some(Vec::new()) }",
        "ThreadGuard::enter(Role::Feeder)",
        "chunk.extend_from_slice(c);",
        "ThreadGuard::enter(Role::Reader)",
        "dec.read_block(spent)",
        "if let Some(ref mut out) = collected",
        "out.extend_from_slice(&block);",
        "spent = block;",
        "drop(dec);",
        "let do_sha = verify_first && rep == 0;",
        "let t0 = Instant::now();",
        "ThreadGuard::enter(Role::Main)",
        "mibz2::decode(&data)",
        "if do_sha { Some(out) } else { None }",
        "ThreadGuard::enter(Role::Main)",
        "mibz2::decode_parallel(&data, 10)",
        "if do_sha { Some(out) } else { None }",
        '"10t_stream" => run_stream_10t(&data, do_sha)',
        "let wall_s = t0.elapsed()",
        "stage_perf::finish_rep_json()",
    ):
        pos = driver.index(marker, pos) + len(marker)
    stream = patch[patch.index("# 8. src/parallel.rs") :]
    for role in ("Scanner", "Worker"):
        assert stream.count(f"ThreadGuard::enter(crate::stage_perf::Role::{role})") == 1
    assert "Stage::HuffmanScan" in stream
    print("source verified: consumer, worker and scanner guards and conditions on output")


def role(g, labels):
    """The role's calibrated task time includes recorded activity only."""
    guard = g["threads"]
    calibration = context_time.fields(g["empty_pmus"], labels)
    assert g["empty_reads"] == 64 * guard and calibration["w"] == guard
    c = Counter(cal=calibration["en"], cal_mux=calibration["mux"])
    for tag, s in g["stages"].items():
        assert sum(s["core_type_ns"].values()) == s["ns"]
        bucket = context_time.fields(s["pmus"], labels)
        group = {"other_overhead": "O", "magic_scan": "M"}.get(tag, "B")
        c[group] += bucket["en"]
        c["ns"] += s["ns"]
        c["en"] += bucket["en"]
        c["entries"] += s["entries"]
        c["w"] += bucket["w"]
        c["mux"] += bucket["mux"]
        c["negative_stages"] += s["ns"] < bucket["en"]
        if tag in FINAL:
            c["final"] += bucket["en"]
        c[group + "_elapsed"] += s["ns"]
    assert c["w"] == 2 * c["entries"] + guard
    assert c["B"] + c["O"] + c["M"] == c["en"]
    c["active"] = c["cal"] + c["en"]
    return c


def record(mode, row, name):
    """The direct phases are disjoint, the stream roles can overlap."""
    p = row["perf"]
    assert row["mode"] == mode and p["pass"] == name and not p["errors"]
    assert (row["in_bytes"], row["out_bytes"]) == ledger.DATA[ledger.X][:2]
    assert row["sha256"] == (None if row["rep"] else ledger.SHA_OUTPUT)
    assert {k: g["threads"] for k, g in p["roles"].items()} == ROLES[mode]
    (pmu,) = p["pmus"]
    assert pmu["name"] == "cpu"
    labels = [e["label"] for e in pmu["events"]]
    cells = {k: role(g, labels) for k, g in p["roles"].items()}
    total = Counter()
    for k, r in cells.items():
        total.update(r)
        places = 9 if mode == DIRECT and k == "worker" else ROLES[mode][k]
        r["floor"] = r["ns"] / places
    total["wall"] = round(row["wall_s"] * 1e9)
    total["floor"] = max(r["floor"] for r in cells.values())
    if mode == STREAM:
        assert cells["reader"]["B"] == cells["feeder"]["B"] == total["M"] == 0
        assert cells["scanner"]["B"] and cells["worker"]["B"]
    if mode == DIRECT:
        context_time.check(row, name)
        total["floor"] = sum(
            max(cells["main"][k], cells["worker"][k] / 9) for k in ("M_elapsed", "B_elapsed")
        )
    assert total["floor"] <= total["wall"] + 500
    return total, cells


def emit(*fields):
    """Use worker-ms for all times except the wall and phase length."""
    print(*(f"{x / 1e6:.6f}" if type(x) is float else x for x in fields))


def summarize(layout, mode, start, points):
    """Apply the same weights to passes and to all rows within a lifetime."""
    key = (layout, mode, start)
    assert len(points) == (3 if start == "first" else 18)
    values = {}
    for k in KEYS:
        values[k] = float(mean(t[k] for t, _ in points))
    mux = sum(t["mux"] + t["cal_mux"] for t, _ in points)
    negative = sum(t["negative_stages"] for t, _ in points)
    emit("total", *key, *values.values(), mux, negative)
    for k in ROLES[mode]:
        group = [p[k] for _, p in points]
        for tag in ("floor", "ns", "en", "active", "B", "O"):
            values[k, tag] = float(mean(r[tag] for r in group))
        fraction = values[k, "en"] / values[k, "ns"]
        values[k, "fraction"] = fraction
        ds = [r["ns"] - r["en"] for r in group]
        emit(
            "role",
            *key,
            k,
            *(values[k, tag] for tag in ("floor", "ns", "en", "active", "B", "O")),
            f"{fraction:.6f}",
            sum(v < 0 for v in ds),
            float(min(ds)),
            float(max(ds)),
        )
    return values


def compare(layout, data):
    """Apply every forecast to a layout, with the later records kept apart."""

    def decision(label, ok, *v):
        emit("decision", layout, label, "met" if ok else "miss", *v)

    def lifetime(key):
        f, t = data[key, "first"], data[key, "later"]
        return f, t

    d, dd = lifetime(DIRECT)
    s, ss = lifetime(STREAM)
    q, qq = lifetime(SERIAL)
    for label, original, follow in [(DIRECT, d, dd), (STREAM, s, ss), (SERIAL, q, qq)]:
        wall = follow["wall"] - original["wall"]
        other = follow["O"] - original["O"]
        emit("later_minus_first", layout, label, wall, other, wall - other)
    first = s["wall"] - d["wall"]
    later = ss["wall"] - dd["wall"]
    decision("stream_more_kept", first >= 20e6, first)
    decision("stream_less_later", later <= -20e6, later)
    reader = s["reader", "en"] - ss["reader", "en"]
    decision("reader_extra", reader > 80e6, reader)
    for k, x, want in (("first", s, True), ("later", ss, False)):
        fraction = x["reader", "fraction"]
        decision("reader_share_" + k, fraction > 0.5 if want else fraction < 0.1, f"{fraction:.6f}")
    both = sum(s[k, "active"] - ss[k, "active"] for k in ("reader", "feeder"))
    extra = s["active"] - ss["active"]
    decision("endpoints_majority", extra > 0 and both > extra / 2, both, extra)
    floors = [ss[k, "floor"] for k in ("scanner", "feeder", "worker")]
    decision("scanner_longest", floors[0] > max(floors[1:]), *floors)
    share = ss["scanner", "fraction"]
    decision("scanner_busy", share > 0.8, f"{share:.6f}")
    wait = ss["worker", "fraction"] - s["worker", "fraction"]
    decision("worker_inactive_rise", wait >= 0.10, f"{wait:.6f}")
    saves = d["B"] - s["worker", "active"] - s["scanner", "active"]
    final = d["final"] - s["final"]
    decision("workers_less", saves > 150e6, saves)
    decision("output_majority", saves > 0 and final > saves / 2, final, saves)
    decision("serial_less", q["B"] < d["B"], d["B"] - q["B"])
    decision("serial_other", qq["O"] - q["O"] > 15e6, qq["O"] - q["O"])


def main():
    """Read all archived repetitions. No local timing or redrawing."""
    source()
    d = ledger.bundle("stage-counters-i9", "20261219T092746", barrier.PIN)
    assert d["decoder-pin.txt"].decode().strip() == ledger.V33
    assert ledger.DATA[ledger.X][2] in d["corpus.sha256"].decode()
    assert d["decoded-ref.sha256"].split()[0].decode() == ledger.SHA_OUTPUT
    print("total layout mode period", *KEYS, "mux negative_stage_cells")
    print(
        "role layout mode period role floor elapsed en active B O en_fraction negative_n delta_min delta_max"
    )
    print("later_minus_first layout mode wall O residual")
    print("pass layout mode pass first_wall later_wall first_en later_en reader_first reader_later")
    for layout in ledger.BUILDS:
        by = {}
        for mode in ROLES:
            groups = defaultdict(list)
            for name in barrier.PASSES:
                rows = ledger.rows(d, f"stage_counters/{layout}-{mode}-{name}.jsonl")
                ledger.check_grid(rows, 7, "rep")
                observation = []
                for r in sorted(rows, key=lambda r: r["rep"]):
                    label = "later" if r["rep"] else "first"
                    point = record(mode, r, name)
                    groups[label].append(point)
                    total, roles = point
                    observation.append(
                        (total["wall"], total["en"], roles.get("reader", {}).get("en", 0))
                    )
                emit(
                    "pass",
                    layout,
                    mode,
                    name,
                    *(
                        float(value)
                        for v in zip(*observation, strict=True)
                        for value in (v[0], mean(v[1:]))
                    ),
                )
            for tag in ["first", "later"]:
                by[mode, tag] = summarize(layout, mode, tag, groups[tag])
        compare(layout, by)


if __name__ == "__main__":
    main()
