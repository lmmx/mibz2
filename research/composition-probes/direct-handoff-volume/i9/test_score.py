#!/usr/bin/env python3
"""Synthetic records only. Exercise the standard bundle checks and our scientific rule."""

import contextlib
import copy
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

import registration as reg
import score
from prepare import ARMS, RUST, JCC
from materialize import file_spec

cp = score.cp
cm = cp.measure_module()
PIN = "a" * 40
DIGEST = "e" * 64


def signature(name):
    role, layout, meter = ARMS[name]
    sha = f"{list(ARMS).index(name) + 1:064x}"
    top = f"file {name} {sha} disassembly {DIGEST}"
    code = [top]
    for k in (*score.HOT, "plan", *(("sparse",) if role == "s" else ())):
        jump = {"wire": "aa,avx,portable", "plan": ("sparse,wire" if role == "s" else "wire")}.get(
            k, "-"
        )
        x, y, z = (3, 15, 0) if k == "avx" else (0, 0, 4 if k == "bits" else 0)
        code.append(
            f"{k} 001 99 0123456789abcdef0000 vpmaskmovd {x} vpmovzxwd {y} vpmovmskb {z} calls {jump}"
        )
    return {
        "arm": name,
        "decoder_base": reg.BASE,
        "role": role,
        "layout": layout,
        "pin": PIN,
        "source": score.INPUTS["src"],
        "rustflags": JCC if layout == "jcc32" else "",
        "rustc": RUST,
        "diagnostic": meter,
        "code": code,
        "sha256": sha,
    }


def fixture(cell):
    r, f, t, label, _ = cell
    arm = label.split("@")[0]
    corpus = Path(f).stem
    spec = file_spec(corpus)
    why = ARMS[arm]
    api = 0.125 if why[0] == "base" or corpus == "text" or t < 10 else 0.123
    row = {
        "round": r,
        "corpus": corpus,
        "threads": t,
        "arm": label,
        "parallel": True,
        "cpus": "0-19",
        "cpus_allowed": ",".join(map(str, range(20))),
        "termination": "success",
        "hash": spec["ab_hash"],
        "out": spec["decoded_bytes"],
        "read_s": 0.015,
        "api_s": api,
        "verify_s": 0.004,
        "wall": api + 0.022,
        "cpu": 0.5,
        "rss_kb": 5000,
        "err": "",
        "sampler_s": 0.002,
        "call_resource": dict.fromkeys(score.RESOURCE, 400),
        "handoff_binary": signature(arm),
    }
    if why[2]:
        w, n, ns = min(t, 10), score.BLOCKS[corpus], round(api * 1e9)
        cap = w * ns
        d = dict.fromkeys(score.CAPACITY + score.NESTED, 0)
        d.update(
            api_ns=ns,
            capacity=cap,
            plan=cap * 6 // 10,
            finish=cap * 3 // 10,
            gap=cap // 10,
            dispatch=cap // 10,
            width=w,
            active=w,
            blocks=n,
            wire=cap // 40,
            wire_calls=n,
            plans=n,
            finishes=n,
            bytes=row["out"],
            epochs=1,
        )
        row["handoff_ledger"] = d
    return row


def generated(plan, i):
    cells = cm.expected_cells(plan, cm.batch_rounds(plan, i))
    raw = [fixture(c) for c in cells]
    env = {
        "host": "some-host",
        "affinity": list(range(20)),
        "kernel": "linux",
        "machine": "x86_64",
        "env": {
            "cpus_allowed": list(range(20)),
            "cores": 10,
            "cpu_quota": {"state": "unlimited"},
            "core_cpus": [f"{i},{i + 10}" for i in range(10)],
        },
        "files": plan["measure"]["files"],
        "executables": plan["measure"]["builds"],
        "ab_records": raw,
        "telemetry_check": True,
    }
    return {
        "index": i,
        "machine": env,
        "samples": cm._match(raw, cells, plan["measure"]),
        "effort_seconds": 300,
    }


def store_batch(directory, batch):
    path = directory / f"batch-{batch['index']:04d}.json"
    path.write_text(json.dumps(batch))
    path.with_suffix(".sha256").write_text(cp.digest(path.read_bytes()))


def final(root, plan, edit=None):
    reg_digest = cp.registration_digest(plan)
    identity = {
        "registration": reg_digest,
        "pin": PIN,
        "host": "some-host",
        "affinity": list(range(20)),
        "kernel": "linux",
        "machine": "x86_64",
    }
    cp.save(root / "identity.json", identity)
    cp.save(root / "plan.json", plan, sort_keys=False)
    count = plan["batches"]
    cp.save(
        root / "completeness.json",
        cp.completeness(reg.NAME + "/test", reg_digest, count - 1, count),
    )
    for i in range(count):
        row = generated(plan, i)
        row["identity"] = identity
        if edit and i == 1:
            edit(row)
        store_batch(root, row)


class Score(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.plan = reg.registration()

    def operate(self, edit=None):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            final(root, self.plan, edit)
            with contextlib.redirect_stdout(io.StringIO()):
                return score.evaluate(root, PIN, self.plan)

    def test_happy(self):
        self.assertEqual(self.operate(), "GAIN")

    def test_decisions(self):
        quiet = (1.0, 0.99, 1.01, 1.0)
        near = (0.996, 0.983, 1.001, 1.0)
        win = (0.987, 0.98, 0.994, 1.0)
        loss = (1.006, 1.002, 1.009, 1.0)
        key = (score.X4, 10, "base")
        keys = [(f, t, a) for f in reg.FILES for t in reg.WIDTHS for a in ("base", "base32")]
        cells = dict.fromkeys(keys, quiet)
        self.assertEqual(score.decide(cells), "UNRESOLVED")
        cells.update({key: near, (score.X4, 10, "base32"): near})
        self.assertEqual(score.decide(cells), "DIRECTION ONLY")
        cells = dict.fromkeys(keys, win)
        self.assertEqual(score.decide(cells), "GAIN")
        for k in [(score.LONG, 10, "base"), (score.X4, 20, "base32")]:
            self.assertEqual(score.decide({**cells, k: quiet}), "DIRECTION ONLY")
        self.assertEqual(score.decide({**cells, ("wikidata", 1, "base32"): loss}), "STOP")
        self.assertEqual(score.decide({**cells, ("text", 1, "base"): loss}), "GAIN")
        self.assertEqual(
            score.decide({**cells, ("text", 8, "base"): (1.016, 1.005, 1.026, 1.0)}), "STOP"
        )
        self.assertEqual(score.decide({**cells, key: (0.98, 0.97, 0.99, 1.021)}), "STOP")

    def test_corrupt_science_even_with_valid_checksums(self):
        def first(b):
            return b["machine"]["ab_records"][0]

        def meter(b):
            return next(
                x["handoff_ledger"] for x in b["machine"]["ab_records"] if "handoff_ledger" in x
            )

        for label, edit in (
            ("missing", lambda b: b["samples"].pop()),
            ("raw", lambda b: first(b).update(api_s=0.3)),
            ("pin", lambda b: b["identity"].update(pin="b" * 40)),
            ("length", lambda b: first(b).update(out=0)),
            ("unstable", lambda b: first(b)["handoff_binary"].update(sha256="1" * 64)),
            ("machine", lambda b: b["machine"].update(affinity=[1, 2])),
            ("pinning", lambda b: first(b).update(cpus_allowed="0-9")),
            ("plans", lambda b: meter(b).update(plans=0)),
            ("gap", lambda b: meter(b).update(gap=444)),
            ("clock", lambda b: meter(b).update(api_ns=100)),
            ("dram", lambda b: meter(b).update(changed_bytes=10**12)),
            ("failure", lambda b: b["samples"][0].update(termination="failure")),
            ("spent", lambda b: b.update(overran=True)),
        ):
            with self.subTest(label):
                with self.assertRaises((ValueError, RuntimeError)):
                    self.operate(edit)

    def test_housing(self):
        m = generated(self.plan, 0)["machine"]
        ident = {k: m[k] for k in ("host", "machine", "affinity", "kernel")}
        ident["housing"] = {"backend": "podman"}
        with self.assertRaises(ValueError):
            score.check_regime(m, ident)
        m["host"] = "housing"
        score.check_regime(m, ident)
        m["env"]["cpu_quota"]["state"] = "unknown"
        with self.assertRaises(ValueError):
            score.check_regime(m, ident)

    def test_instructions_required(self):
        s = signature("s")
        score.check_code(s, "s", PIN)
        s["code"] = [l.replace("vpmaskmovd 3", "vpmaskmovd 0") for l in s["code"]]
        with self.assertRaises(ValueError):
            score.check_code(s, "s", PIN)

    def test_raw_is_opt_in_and_discards_warmup(self):
        plan = copy.deepcopy(self.plan)
        cells = cm.expected_cells(plan, cm.batch_rounds(plan, 0))
        raw = [fixture(c) for c in cells]
        with (
            mock.patch.object(cm, "_run_ab") as run,
            mock.patch.object(cm, "_one_json", return_value={}),
            mock.patch.object(cm, "_digests", return_value=({}, {})),
            mock.patch.object(cm.subprocess, "run", return_value=mock.Mock(returncode=0)),
            tempfile.TemporaryDirectory() as work,
        ):
            for flag in (True, False, None):
                if flag is None:
                    del plan["measure"]["archive_raw"]
                else:
                    plan["measure"]["archive_raw"] = flag
                run.side_effect = [([{"discard": True}], []), (raw, [])]
                out = cm.measure_batch(plan, 0, 60, workdir=work)
                self.assertEqual(out["warmups"], 1)
                self.assertEqual(out["machine"].get("ab_records"), raw if flag else None)
                self.assertEqual(out["samples"], cm._match(raw, cells, plan["measure"]))
            plan["measure"]["archive_raw"] = "yes"
            self.assertTrue(cm.validate_measure(plan))


if __name__ == "__main__":
    unittest.main()
