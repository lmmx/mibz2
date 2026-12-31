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
        self.maps, self.stage_of = [], {0x10: ("induction", "open.rs", "f"), 0x20: ("crc", "crc.rs", "g")}

    def mapped(self, *a):
        self.maps.append(a)

    def address(self, ip):
        return ip - 0x1000 if 0x1000 <= ip < 0x2000 else None

    def symbolise(self, addresses):
        assert set(addresses) <= set(self.stage_of)


def test_samples_keep_the_window_the_kernel_and_the_period() -> None:
    text = """recal_driver 7  1.000000005:  PERF_RECORD_MMAP2 7/7: [0x1000(0x1000) @ 0 00:00 0 0]: r-xp /x/recal_driver

recal_driver 7 1.000000100:      250000 cpu-clock:
\t            1010 \n
recal_driver 7 1.000000200:      250000 cpu-clock:
\tffffffff81000000
\t            1020

w 8 1.000000300: 4000 cycles:P:
\t    7f0000000000

recal_driver 7 1.000000900: 250000 cpu-clock:
\t            1010

"""
    got = attribute.samples(text.splitlines(), Fake(), [(1_000_000_050, 1_000_000_500, 0.00045)])
    assert got["cells"] == {("cpu-clock", 0, 7, "induction", False): 250000, ("cpu-clock", 0, 7, "crc", True): 250000, ("cycles:P", 0, 8, "libc", False): 4000}
    assert model.event_name("cycles:P") == model.event_name("cpu/cycles/") == model.event_name("cpu_core/cycles/u") == "cycles"


def test_callgrind_takes_self_cost_only() -> None:
    with tempfile.TemporaryDirectory() as t:
        p = Path(t) / "c.out"
        p.write_text("events: Ir Dr\nob=(1) /x/recal_driver\nfn=(1) f\n0x10 5 2\n+16 3\ncob=(2) /lib/libc.so.6\ncfn=(2) memcpy\ncalls=1 0x99\n0x20 900 900\nob=(2)\nfn=(2)\n0x99 7 1\nob=(1)\n0x20 1 1\n")
        events, own, other = attribute.callgrind(p, Fake())
    assert (events, own, other) == (["Ir", "Dr"], {0x10: [5, 2], 0x20: [4, 1]}, {"libc.so.6": [7, 1]})


def bundle(t: Path, unmapped: float = 0.0, scale: float = 1.0, early: bool = False) -> Path:
    """A run whose machine has exact prices: 1 ns a strip of induction, 0.01 ns a byte of crc, half of it the kernel's."""
    plan, tag = measure.PLAN, "v0.5.41"
    counts = {k: f["counts"] for k, f in plan["files"].items()}
    out = t / "run"
    out.mkdir()
    true = lambda c: (c["strips"] * 1.0 + c["out"] * 0.01 + c["out"] * unmapped) / 1e6  # noqa: E731
    meta = {"target": tag, "target_commit": measure.commit_of(tag), "reference": "v0.5.33", "reference_commit": "0", "recipe_commit": "0", "modes": ["one"],
            "started": "2027-01-01T00:00:00Z", "plan_sha256": measure.sha256(HERE / "plan.json"), "stages_sha256": measure.sha256(HERE / "stages.py")}
    (out / "run.json").write_text(json.dumps(meta))
    (out / "counts.json").write_text(json.dumps(counts))
    c, wall = counts["x1"], true(counts["x1"])
    cells = [["cpu-clock", 0, 1, "induction", False, c["strips"] * 1.0], ["cpu-clock", 0, 1, "crc", False, c["out"] * 0.005], ["cpu-clock", 0, 1, "crc", True, c["out"] * 0.005]]
    if unmapped:
        cells.append(["cpu-clock", 0, 1, "unmapped", False, c["out"] * unmapped])
    with gzip.open(out / "samples.jsonl.gz", "wt") as f:
        for r in range(3):
            f.write(json.dumps({"release": tag, "mode": "one", "file": "x1", "round": r, "pass": "clock", "ms": [wall], "samples": {}, "lost": 0, "cells": cells}) + "\n")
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
        assert (out / "outcome.txt").read_text().startswith("RECORDED")


def test_a_held_out_wall_before_its_prediction_voids_the_run() -> None:
    with tempfile.TemporaryDirectory() as t:
        out = bundle(Path(t), early=True)
        cal, pre = (json.loads((out / f"{n}.json").read_text()) for n in ("calibration", "predictions"))
        assert "before its prediction" in refused(model.validate, out, cal, pre)


def test_unknown_code_is_not_priced() -> None:
    with tempfile.TemporaryDirectory() as t:
        assert (bundle(Path(t), unmapped=0.001) / "outcome.txt").read_text().startswith("UNMAPPED")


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


def test_plan_measures_only_what_a_release_invalidated() -> None:
    mode = lambda share: {"stages": {"induction": {"share": 0.9}, "magic_scan": {"share": share}}}  # noqa: E731
    files = {"induction": ["src/open.rs"], "magic_scan": ["src/pooled.rs"]}
    docs = {"v0.5.41": {"calibration": {"commit": "c", "modes": {m: mode(0.005 if m == "one" else 0.1) for m in measure.PLAN["modes"]}},
                        "ledger": {"modes": {m: {"files": files} for m in measure.PLAN["modes"]}}}}
    ask = lambda names, build=(), tag="v0.5.42": recalibrate.assess(tag, docs, lambda c, t: (set(names), list(build)))  # noqa: E731
    assert ask(["src/python.rs"])["measure"] == []
    got = ask(["src/pooled.rs"])
    assert got["measure"] == ["whole", "stream", "memory"]  # `one` spends under 1% there
    assert list(got["modes"]["one"]["invalidated"]) == ["magic_scan"] and got["modes"]["one"]["applies"] == ["induction"]
    assert ask([], ["default features"])["measure"] == list(measure.PLAN["modes"])
    assert ask([], tag="v0.5.40")["measure"] == list(measure.PLAN["modes"])  # a later calibration says nothing of an earlier release
    partial = copy.deepcopy(docs)
    partial["v0.5.42"] = copy.deepcopy(docs["v0.5.41"])
    partial["v0.5.42"]["calibration"]["modes"] = {"whole": mode(0.1)}
    got = recalibrate.assess("v0.5.43", partial, lambda c, t: (set(), []))
    assert (got["modes"]["whole"]["from"], got["modes"]["one"]["from"]) == ("v0.5.42", "v0.5.41")


def test_published_ledgers_match_their_tags() -> None:
    for tag, d in recalibrate.held().items():
        led = d["ledger"]
        assert (led["release"], led["input"]) == (tag, measure.PLAN["files"]["x1"]["counts"])
        assert led["modes"]["one"]["exact"] and set(led["modes"]) == set(measure.PLAN["modes"])
        if "calibration" in d:
            assert d["calibration"]["commit"] == led["commit"] and "validation" in d


def test_counts_of_a_real_file() -> None:
    if not shutil.which("rustc"):
        return
    r = subprocess.run(["rustc", "--edition", "2021", "-O", "--emit", "metadata", "-o", "/dev/null", str(HERE / "counts.rs")], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr


if __name__ == "__main__":
    for name, f in list(globals().items()):
        if name.startswith("test_"):
            f()
            print("ok", name)
