#!/usr/bin/env python3
"""The recalibration's own tests: no perf, no build, no network."""

from __future__ import annotations

import copy
import gzip
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import attribute  # noqa: E402
import measure  # noqa: E402
import model  # noqa: E402
import recalibrate  # noqa: E402
import stages  # noqa: E402


def refused(f, *a) -> str:
    try:
        f(*a)
    except SystemExit as e:
        return str(e)
    raise AssertionError("not refused")


def test_an_address_takes_the_stage_of_its_innermost_known_frame() -> None:
    src = "/w/v/src/"
    frames = [("core::ptr::read::<u64>", "/rustc/x/library/core/src/ptr.rs"), ("mibz2::bits::Bits::peek", src + "bits.rs"),
              ("mibz2::joined::fused::front::<true>", src + "joined/fused.rs"), ("mibz2::pooled::run", src + "pooled.rs")]
    assert stages.stage(frames, "/w/v")[0] == "huffman_scan"
    assert stages.stage(frames[2:], "/w/v")[0] == "joined_front"
    assert stages.inner_files(frames[2:], "/w/v") == ("joined/fused.rs",)
    # a helper that several stages share goes by its caller, and still counts among the stage's files
    helped = [("mibz2::open::long_word", src + "open.rs"), ("mibz2::open::lanes::go", src + "open/lanes.rs")]
    assert stages.stage(helped, "/w/v")[0] == "chase_or_walk"
    assert stages.inner_files(helped, "/w/v") == ("open.rs", "open/lanes.rs")
    assert stages.stage([("mibz2::brand_new::f", src + "brand_new.rs")], "/w/v")[0] == "unmapped"
    assert stages.stage([("main", "/w/v/examples/recal_driver.rs")], "/w/v")[0] == "driver"


def test_every_rule_names_a_stage_with_a_unit() -> None:
    assert {s for _, _, s in stages.RULES} <= set(stages.STAGES)
    assert set(stages.STAGES) | set(stages.OUTSIDE) == set(model.UNITS)
    assert set(model.UNITS.values()) <= set(measure.PLAN["files"]["x1"]["counts"])


class Fake:
    """A binary mapped at 0x1000 whose two addresses are known."""

    exe = Path("recal_driver")

    def __init__(self):
        self.maps, self.libc, self.stage_of = [], [], {0x10: ("induction", "open.rs", "f"), 0x20: ("crc", "crc.rs", "g"), 0x30: ("other_overhead", None, "finish_grow"), 0x40: ("driver", None, "main")}

    def mapped(self, *a):
        self.maps.append(a)

    def address(self, ip):
        return ip - 0x1000 if 0x1000 <= ip < 0x2000 else None

    def symbolise(self, addresses):
        assert set(addresses) <= set(self.stage_of)


def test_samples_keep_the_window_the_kernel_and_the_period() -> None:
    text = """recal_driver 7  1.000000005:  PERF_RECORD_MMAP2 7/7: [0x0(0x2000) @ 0 00:00 0 0]: r--p /x/recal_driver
recal_driver 7  1.000000005:  PERF_RECORD_MMAP2 7/7: [0x1000(0x1000) @ 0 00:00 0 0]: r-xp /x/recal_driver
recal_driver 7  1.000000006:  PERF_RECORD_MMAP2 7/7: [0x7f0000000000(0x1000) @ 0 00:00 0 0]: r-xp /lib/libc.so.6

recal_driver 7 1.000000100:      250000 cpu-clock:
\t            1010 \n
recal_driver 7 1.000000200:      250000 cpu-clock:
\tffffffff81000000
\t            1020

w 8 1.000000300: 4000 cycles:P:
\t    7f0000000000

w 8 1.000000310: 4000 cycles:P:
\t    7e0000000000

w 8 1.000000320: 4000 cycles:P:
\tffffffff81000000
\t    7f0000000010
\t    7f0000000020
\t            1030
\t            1010
\t            1020

recal_driver 7 1.000000330: 4000 cycles:P:
\tffffffff81000000
\t    7f0000000010
\t            1030
\t            1040

recal_driver 7 1.000000900: 250000 cpu-clock:
\t            1010

"""
    got = attribute.samples(text.splitlines(), Fake(), [(1_000_000_050, 1_000_000_500, 0.00045)])
    assert got["cells"] == {("cpu-clock", 0, 7, "induction", False): 250000, ("cpu-clock", 0, 7, "crc", True): 250000, ("cycles:P", 0, 8, "libc", False): 4000,
                            ("cycles:P", 0, 8, "unmapped", False): 4000,  # in no mapping: not taken for libc's
                            ("cycles:P", 0, 8, "induction", True): 4000,  # libc's, of the stage that called it
                            ("cycles:P", 0, 7, "driver", True): 4000}
    assert got["through_libc"] == {("cycles:P", "libc", False): 4000, ("cycles:P", "induction", True): 4000, ("cycles:P", "driver", True): 4000}
    assert got["places"]["cycles:P", 0x10, True] == 4000
    assert got["user_only"] == []
    denied = attribute.samples(text.replace("cpu-clock:", "cpu-clock:u:").splitlines(), Fake(), [(1_000_000_050, 1_000_000_500, 0.00045)])
    assert denied["user_only"] == ["cpu-clock:u"]
    assert model.event_name("cycles:P") == model.event_name("cpu/cycles/") == model.event_name("cpu_core/cycles/u") == "cycles"


def test_callgrind_takes_self_cost_only() -> None:
    with tempfile.TemporaryDirectory() as t:
        p = Path(t) / "c.out"
        p.write_text("events: Ir Dr\nob=(1) /x/recal_driver\nfn=(1) f\n0x10 5 2\n+16 3\ncob=(2) /lib/libc.so.6\ncfn=(2) memcpy\ncalls=1 0x99\n0x20 900 900\nob=(2)\nfn=(2)\n0x99 7 1\nob=(1)\n0x20 1 1\n")
        events, own, other = attribute.callgrind(p, Fake())
    assert (events, own, other) == (["Ir", "Dr"], {0x10: [5, 2], 0x20: [4, 1]}, {"libc.so.6": [7, 1]})


def bundle(t: Path, unmapped: float = 0.0, scale: float = 1.0, early: bool = False, cpu: str = "Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz", lost: int = 0) -> Path:
    """A run whose machine has exact prices: 1 ns a strip of induction, 0.01 ns a byte of crc, half of it the kernel's."""
    plan, tag = measure.PLAN, "v0.5.41"
    counts = {k: f["counts"] for k, f in plan["files"].items()}
    out = t / "run"
    out.mkdir()
    true = lambda c: (c["strips"] * 1.0 + c["out"] * 0.01 + c["out"] * unmapped) / 1e6  # noqa: E731
    meta = {"target": tag, "target_commit": measure.commit_of(tag), "reference": "v0.5.33", "reference_commit": "0", "recipe_commit": "0", "modes": ["one"], "machine": {"cpu": cpu}, "absent": [],
            "started": "2027-01-01T00:00:00Z", "plan_sha256": measure.sha256(HERE / "plan.json"), "stages_sha256": measure.sha256(HERE / "stages.py")}
    (out / "run.json").write_text(json.dumps(meta))
    (out / "counts.json").write_text(json.dumps(counts))
    c, wall = counts["x1"], true(counts["x1"])
    cells = [["cpu-clock", 0, 1, "induction", False, c["strips"] * 1.0], ["cpu-clock", 0, 1, "crc", False, c["out"] * 0.005], ["cpu-clock", 0, 1, "crc", True, c["out"] * 0.005]]
    if unmapped:
        cells.append(["cpu-clock", 0, 1, "unmapped", False, c["out"] * unmapped])
    with gzip.open(out / "samples.jsonl.gz", "wt") as f:
        for r in range(3):
            f.write(json.dumps({"release": tag, "mode": "one", "file": "x1", "round": r, "pass": "clock", "ms": [wall], "samples": {"cpu-clock": 1000}, "lost": lost, "cells": cells}) + "\n")
    walls = [{"release": tag, "mode": "one", "file": "x1", "round": r, "t0": r, "ms": [wall]} for r in range(3)]
    walls += [{"release": tag, "mode": "one", "file": f, "round": r, "t0": 50 if early else 200 + r, "ms": [scale * true(counts[f])]} for r in range(3) for f in ("c02", "c05")]
    (out / "walls.jsonl").write_text("".join(json.dumps(w) + "\n" for w in walls))
    calibration = model.calibrate(out)
    predictions = model.predict(calibration, counts, plan) | {"written_at_monotonic_ns": 100}
    (out / "calibration.json").write_text(json.dumps(calibration))
    (out / "predictions.json").write_text(json.dumps(predictions))
    if not early:
        validation = model.validate(out, calibration, predictions)
        (out / "validation.json").write_text(json.dumps(validation))
        (out / "outcome.txt").write_text(model.outcome(calibration, validation) + "\n")
    return out


def test_prices_are_recovered_and_carry_to_another_file() -> None:
    with tempfile.TemporaryDirectory() as t:
        out = bundle(Path(t), scale=1.25)
        cal, val = (json.loads((out / f"{n}.json").read_text()) for n in ("calibration", "validation"))
        got = cal["modes"]["one"]["stages"]
        assert abs(got["induction"]["user_ns_per_unit"] - 1.0) < 1e-9 and got["induction"]["kernel_ms"] == 0
        assert abs(got["crc"]["user_ns_per_unit"] - 0.005) < 1e-12 and abs(got["crc"]["kernel_ns_per_byte"] - 0.005) < 1e-12
        # the held-out machine ran 1.25 times slower than priced: the error says so
        assert all(abs(c["error_pct"] + 20) < 1e-6 for c in val["cells"]) and abs(val["mean_abs_error_pct"] - 20) < 1e-6
        assert cal["reference"]["verdict"] == "NOT_CHECKED"
        # nothing compared the split with the counters: recorded, but not as an established one
        assert cal["provisional"] and (out / "outcome.txt").read_text().startswith("RECORDED PROVISIONAL")


def test_a_held_out_wall_before_its_prediction_voids_the_run() -> None:
    with tempfile.TemporaryDirectory() as t:
        out = bundle(Path(t), early=True)
        cal, pre = (json.loads((out / f"{n}.json").read_text()) for n in ("calibration", "predictions"))
        assert "before its prediction" in refused(model.validate, out, cal, pre)


def test_unknown_code_is_not_priced() -> None:
    with tempfile.TemporaryDirectory() as t:
        assert (bundle(Path(t), unmapped=0.001) / "outcome.txt").read_text().startswith("UNMAPPED")


def test_a_run_that_lost_samples_or_left_the_i9_is_not_published() -> None:
    with tempfile.TemporaryDirectory() as t:
        assert "perf lost" in (bundle(Path(t), lost=11) / "outcome.txt").read_text()
    with tempfile.TemporaryDirectory() as t:
        out, store = bundle(Path(t), cpu="Intel(R) Xeon(R) Processor"), Path(t) / "calibrations"
        assert "not a calibration of the i9-10900K" in refused(recalibrate.publish, out, "evidence", store)
        assert not store.exists()


def test_the_reference_is_held_to_the_points_both_ways() -> None:
    row = lambda **k: {n: {"sampled_pct": s, "bracketed_pct": b} for n, (s, b) in k.items()}  # noqa: E731
    assert model.compare(row(induction=(30, 31), wiring=(69, 69), libc=(1, 0)))["apart"] == []
    assert model.compare(row(induction=(34, 30), wiring=(66, 70)))["apart"] == ["induction", "wiring"]
    # what the first run on the i9 found: a copy that spelling asks of libc is not explained away
    assert "spelling" in model.compare(row(induction=(30, 30), spelling=(65, 70), libc=(5, 0)))["apart"]
    # three small excesses that together are a large one
    assert model.compare(row(induction=(38.5, 40), wiring=(18.5, 20), chase=(8.5, 10), spelling=(21.5, 20), rle1=(6.5, 5), crc=(6.5, 5)))["apart"] == ["spell+settle"]


def reference_rows(skew: float = 0.0, lost: int = 0, without: str = "") -> list[dict]:
    """The reference sampled just as December's counters had it, but for `skew` of spelling read as crc."""
    frozen = json.loads(model.FROZEN_REFERENCE.read_text())["builds"]["default"]
    rows = []
    for mode, name in model.REFERENCE_MODES.items():
        cycles = {s: v["cycles_med"] for s, v in frozen[name]["roles"]["all"]["stages"].items()}
        if mode in model.FREED:  # part of it is the freeing, which the driver does
            cycles |= {"driver": 0.6 * cycles["other_overhead"], "other_overhead": 0.4 * cycles["other_overhead"]}
        moved = skew * cycles.get("spelling", 0)
        cycles |= {"crc": cycles["crc"] + moved} | ({"spelling": cycles["spelling"] - moved} if "spelling" in cycles else {})
        if mode != without:
            rows.append({"release": "v0.5.33", "mode": mode, "pass": "core", "lost": lost, "samples": {"cycles": 1000}, "cells": [["cycles", 0, 1, s, False, c] for s, c in cycles.items()]})
    return rows


def test_the_reference_agrees_only_if_every_route_and_stage_is_there() -> None:
    commit = json.loads(model.FROZEN_REFERENCE.read_text())["source"]["decoder_commit"]
    meta = {"reference": "v0.5.33", "reference_commit": commit, "modes": list(measure.PLAN["modes"])}
    good = model.reference_check(meta, reference_rows())
    assert good["verdict"] == "AGREES" and set(good["modes"]) == set(model.REFERENCE_MODES)
    for mode in model.REFERENCE_MODES:
        short = model.reference_check(meta, reference_rows(without=mode))
        assert (short["verdict"], short["missing"]) == ("NOT_CHECKED", [mode])
        assert model.reference_check(meta | {"modes": [mode]}, reference_rows())["verdict"] == "AGREES"
    moved = model.reference_check(meta, reference_rows(skew=0.3))
    assert moved["verdict"] == "DIFFERS" and moved["modes"]["whole"]["apart"] == ["crc", "spelling"]


def test_lost_samples_of_the_reference_void_the_run() -> None:
    commit = json.loads(model.FROZEN_REFERENCE.read_text())["source"]["decoder_commit"]
    with tempfile.TemporaryDirectory() as t:
        out = bundle(Path(t))
        calibration, validation = (json.loads((out / f"{n}.json").read_text()) for n in ("calibration", "validation"))
        for lost, says in ((10, "RECORDED: "), (11, "VOID: one: perf lost 11 samples of the reference")):
            ref = model.reference_check({"reference": "v0.5.33", "reference_commit": commit, "modes": ["one"]}, reference_rows(lost=lost))
            assert model.outcome(calibration | {"reference": ref, "provisional": False}, validation).startswith(says)


def test_includes_are_sources_of_the_stage() -> None:
    with tempfile.TemporaryDirectory() as t:
        src = Path(t) / "src/joined"
        src.mkdir(parents=True)
        (src / "fused.rs").write_text('global_asm!(include_str!("lanes.s"), include_str!("fused.s")); include!("fused_test.rs");')
        for n in ("lanes.s", "fused.s", "fused_test.rs"):
            (src / n).write_text("")
        assert attribute.with_includes(["src/joined/fused.rs"], Path(t)) == ["src/joined/fused.rs", "src/joined/fused.s", "src/joined/lanes.s"]


def test_publish_remakes_the_receipts_and_never_rewrites_one() -> None:
    with tempfile.TemporaryDirectory() as t:
        out, store = bundle(Path(t)), Path(t) / "calibrations"
        assert "no ledger" in refused(recalibrate.publish, out, "evidence", store)
        (store / "v0.5.41").mkdir(parents=True)
        (store / "v0.5.41/ledger.json").write_text("{}")
        recalibrate.publish(out, "evidence", store)
        recalibrate.publish(out, "evidence", store)  # the same again changes nothing
        assert "not rewritten" in refused(recalibrate.publish, out, "elsewhere", store)
        doc = json.loads((out / "calibration.json").read_text())
        doc["modes"]["one"]["stages"]["crc"]["cpu_ms"] *= 1.001
        (out / "calibration.json").write_text(json.dumps(doc))
        assert "not what the samples give" in refused(recalibrate.publish, out, "evidence", store)


def small_docs() -> dict:
    """0.5.41 calibrated and 0.5.42 to come, with the same counts."""
    stages_ = lambda share: {"induction": {"share": 0.9}, "magic_scan": {"share": share}}  # noqa: E731
    files = {"induction": ["src/open.rs"], "magic_scan": ["src/pooled.rs"]}
    count = lambda n: {k: [n, n] for k in ("instructions", "reads", "writes", "l1_misses", "l2_misses")}  # noqa: E731
    ledger = {"modes": {m: {"exact": m == "one", "files": files, "stages": {"induction": count(9000), "magic_scan": count(50)}} for m in measure.PLAN["modes"]}}
    cal = {"commit": "c", "provisional": False, "modes": {m: {"stages": stages_(0.005 if m == "one" else 0.1)} for m in measure.PLAN["modes"]}}
    return {"v0.5.41": {"calibration": cal, "ledger": ledger}, "v0.5.42": {"ledger": copy.deepcopy(ledger)}}


def ask(docs: dict, names=(), build=(), tag: str = "v0.5.42") -> dict:
    return recalibrate.assess(tag, docs, lambda c, t: (set(names), list(build)))


EVERY = list(measure.PLAN["modes"])


def test_plan_measures_only_what_a_release_invalidated() -> None:
    docs = small_docs()
    assert ask(docs)["measure"] == [] and ask(docs, ["src/open/lanes_tests.rs"])["measure"] == []
    got = ask(docs, ["src/pooled.rs"])
    assert got["measure"] == ["whole", "stream", "memory"]  # `one` spends under 1% there
    assert list(got["modes"]["one"]["invalidated"]) == ["magic_scan"] and got["modes"]["one"]["applies"] == ["induction"]
    assert ask(docs, build=["default features"])["measure"] == EVERY
    docs["v0.5.43"] = copy.deepcopy(docs["v0.5.42"]) | {"calibration": {"commit": "d", "provisional": False, "modes": {"whole": docs["v0.5.41"]["calibration"]["modes"]["whole"]}}}
    docs["v0.5.44"] = docs["v0.5.42"]
    got = ask(docs, tag="v0.5.44")
    assert (got["modes"]["whole"]["from"], got["modes"]["one"]["from"]) == ("v0.5.43", "v0.5.41")
    docs["v0.5.40"] = docs["v0.5.42"]
    assert ask(docs, tag="v0.5.40")["measure"] == EVERY  # a later calibration says nothing of an earlier release


def test_a_file_no_stage_lists_lapses_every_stage() -> None:
    got = ask(small_docs(), ["src/whole.rs"])
    assert got["measure"] == EVERY and all(e["applies"] == [] for e in got["modes"].values())


def test_code_that_steers_the_others_lapses_its_whole_route() -> None:
    docs = small_docs()
    docs["v0.5.41"]["ledger"]["modes"]["whole"]["files"]["other_overhead"] = ["src/demand_zero.rs"]
    for m in ("one", "stream", "memory"):
        docs["v0.5.41"]["ledger"]["modes"][m]["files"] = {"induction": ["src/open.rs"], "magic_scan": ["src/pooled.rs"]}
    got = ask(docs, ["src/demand_zero.rs"])
    assert got["measure"] == ["whole"] and got["modes"]["whole"]["applies"] == []


def test_a_lost_record_counts_its_samples() -> None:
    lines = ["w 8 1.0: PERF_RECORD_LOST lost 34", "w 8 1.0: PERF_RECORD_LOST_SAMPLES lost 6"]
    assert attribute.samples(lines, Fake(), [(0, 1, 1.0)])["lost"] == 40


def test_the_reference_is_sampled_whatever_is_measured() -> None:
    assert measure.reference_modes(["whole", "memory"]) == ["whole"]
    assert measure.reference_modes(["memory"]) == measure.PLAN["reference_modes"]


def test_changed_work_lapses_a_price_whatever_the_files_say() -> None:
    docs = small_docs()
    docs["v0.5.42"]["ledger"]["modes"]["one"]["stages"]["magic_scan"]["instructions"] = [3000, 3000]
    got = ask(docs)
    assert got["measure"] == ["one"] and list(got["modes"]["one"]["invalidated"]) == ["magic_scan"]  # though its old share was 0.5%
    docs = small_docs()
    docs["v0.5.42"]["ledger"]["modes"]["whole"]["stages"]["joined_front"] = {k: [900, 900] for k in ("instructions", "reads", "writes", "l1_misses", "l2_misses")}
    got = ask(docs)
    assert got["measure"] == ["whole"] and got["modes"]["whole"]["invalidated"]["joined_front"]["work"] is None
    # what two runs of one build differ by at ten threads is no change
    docs = small_docs()
    docs["v0.5.42"]["ledger"]["modes"]["whole"]["stages"]["magic_scan"]["instructions"] = [52, 53]
    assert ask(docs)["measure"] == []


def test_no_price_is_said_to_apply_without_a_ledger() -> None:
    docs = small_docs()
    del docs["v0.5.42"]
    assert "has no ledger" in refused(ask, docs)


def test_the_held_ledger_catches_the_assembly_and_the_unlisted() -> None:
    docs = {"v0.5.41": {"ledger": recalibrate.held()["v0.5.41"]["ledger"]}}
    ledger = docs["v0.5.41"]["ledger"]
    docs["v0.5.41"]["calibration"] = {"commit": "c", "provisional": False, "modes": {m: {"stages": {s: {"share": 0.07} for s in v["stages"]}} for m, v in ledger["modes"].items()}}
    docs["v0.5.42"] = {"ledger": ledger}
    for f in ("src/joined/fused.s", "src/joined/lanes.s", "src/joined/fused.rs"):
        assert "joined_front" in ask(docs, [f])["modes"]["whole"]["invalidated"], f
    for f in ("src/whole.rs", "src/placed.rs"):
        assert ask(docs, [f])["measure"] == EVERY, f
    for f in ("src/demand_zero.rs", "src/placed/contiguous/budget.rs", "src/placed/contiguous.rs", "src/coop.rs", "src/parallel.rs"):
        assert "spelling" in ask(docs, [f])["modes"]["whole"]["invalidated"], f


def test_published_ledgers_match_their_tags() -> None:
    for tag, d in recalibrate.held().items():
        led = d["ledger"]
        assert (led["release"], led["input"]) == (tag, measure.PLAN["files"]["x1"]["counts"])
        assert led["modes"]["one"]["exact"] and set(led["modes"]) == set(measure.PLAN["modes"])
        if "calibration" in d:
            assert d["calibration"]["commit"] == led["commit"] and "validation" in d


def test_the_counter_compiles() -> None:
    if not shutil.which("rustc"):
        return
    with tempfile.TemporaryDirectory() as t:
        out = str(Path(t) / "counts.rmeta")
        r = subprocess.run(["rustc", "--edition", "2021", "-O", "--emit", "metadata", "-o", out, str(HERE / "counts.rs")], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr


if __name__ == "__main__":
    for name, f in list(globals().items()):
        if name.startswith("test_"):
            f()
            print("ok", name)
