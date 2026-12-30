#!/usr/bin/env python3
"""python3 bench/test_release_recheck.py: the one recheck of a failed release preflight cell."""

import copy
import hashlib
import io
import json
import sys
import tarfile
import tempfile
import unittest
import unittest.mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_preflight as rp  # noqa: E402
import release_recheck as rr  # noqa: E402
import test_release_preflight as fx  # noqa: E402

CAND, BASE, PIN = "c" * 40, "b" * 40, "a" * 40
RECIPE = "bench-release-0518-wikidata-2t-i9"
SCRIPT = "research/composition-probes/release-0518-wikidata-2t/child.sh"
CORPUS_SHA, HASH = "e" * 64, fx.CORPUS_META["wikidata"]["hash"]
RUSTC = "rustc 1.99.1 (abc 2026-11-01)"
BATCHES, PER = 4, 80


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def plan(cand=CAND, base=BASE):
    return {
        "schema": 2,
        "roles": {"candidate": cand, "baseline": base},
        "batches": BATCHES,
        "rounds_per_batch": PER,
        "measure": {
            "ab": "target/release/examples/ab",
            "prepare": list(rr.PREPARE),
            "arms": [f"{a}@{SCRIPT}" for a in rr.ARMS],
            "threads": [2],
            "files": {"corpora/wikidata.bz2": CORPUS_SHA},
            "args": list(rr.AB_ARGS),
        },
    }


def script(base=BASE):
    return f"#!/usr/bin/env bash\nBASE={base}\n".encode()


def batches(pin=PIN, ratio=1.0, spread=0.02, body=None):
    """The batches' records: `ratio` with an alternating +-spread, candidate first in rounds 0, 3 mod 4."""
    out = []
    for i in range(BATCHES):
        samples = []
        for r in range(i * PER, (i + 1) * PER):
            first = r % 4 in (0, 3)
            for arm in rr.ARMS:
                wall = 0.12 * (ratio * (1 + spread * (1 if (r // 4) % 2 else -1)) if arm == "candidate" else 1)
                samples.append({
                    "arm": f"{arm}@{SCRIPT}", "round": r, "threads": 2, "file": "corpora/wikidata.bz2", "wall": wall,
                    "err": "", "termination": "success", "hash": HASH, "position": int((arm == "candidate") != first),
                })
        out.append({
            "index": i,
            "identity": {"pin": pin},
            "machine": {
                "env": {"cores": 10, "cpus": 20},
                "files": {"corpora/wikidata.bz2": CORPUS_SHA},
                "executables": {SCRIPT: sha(body or script()), "target/release/examples/ab": "f" * 64},
            },
            "samples": samples,
        })
    return out


def tarball(plan_, records, toolchain=RUSTC, drop=(), alter=None):
    files = {"plan.json": json.dumps(plan_).encode(), "toolchain.txt": f"{toolchain}\nbinary: rustc\n".encode()}
    for i, rec in enumerate(records):
        raw = json.dumps(rec).encode()
        files[f"batch-{i:04}.json"] = raw
        files[f"batch-{i:04}.sha256"] = sha(raw).encode()
    if alter:
        files[alter] = b"0" * 64
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tf:
        for name, data in files.items():
            if name not in drop:
                info = tarfile.TarInfo(f"run/{name}")
                info.size = len(data)
                tf.addfile(info, io.BytesIO(data))
    return buf.getvalue()


def verdict(**ratios):
    """A preflight's judgement with wikidata 2T slower unless `ratios` (corpus_threads=) say otherwise."""
    walls = {("wikidata", 2): 1.03}
    walls.update({(k.split("_")[0], int(k.split("_")[1])): v for k, v in ratios.items()})
    v = rp.judge_runs(fx.make_paired_rows(rounds=12, wall_ratios=walls))
    return {**v, "recorded_outcome": "VALID FAIL: primary wall regression"}


VERDICT = verdict()


def line(cand=CAND, base=BASE, cell="wikidata:2", recipe=RECIPE):
    return f"release-preflight-recheck: {cand} {base} {cell} {recipe}"


class Case:
    """Everything `judge` reads, each piece replaceable."""

    def __init__(self):
        self.verdict, self.plan, self.archived = VERDICT, plan(), None
        self.records, self.body = batches(), script()
        self.attempts, self.others = [f"20261230T115953Z-{PIN[:12]}"], {}
        self.sections = [("one recheck", line())]
        self.changed, self.on_master = ["Justfile", ".just/release-0518-wikidata-2t-i9.just", "frontier/x.md"], True
        self.tar, self.sidecar, self.receipts, self.fields = {}, None, {}, {}
        self.inputs = {"corpus_wikidata_sha256": CORPUS_SHA, "candidate_toolchain": f"{RUSTC} | cargo 1.99.1"}

    def judge(self):
        raw = tarball(self.archived or self.plan, self.records, **self.tar)
        attempt = f"{RECIPE}/{self.attempts[0]}"
        ev = {"evidence_commit": "d" * 40, "bundle": f"{attempt}-batch-0003.tar.gz", "sha256": sha(raw)}
        receipts = {
            "started": {"host": "Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz", "pin": PIN},
            "ended": {"exit": 0, "outcome": "passed", "pin": PIN},
            "evidence": {**ev, "completeness": "final", "head": PIN},
        }
        for name, change in self.receipts.items():
            receipts[name] = None if change is None else {**receipts[name], **change}
        shown = {f"{PIN}:bench/cooperative/{RECIPE}.json": json.dumps(self.plan), f"{PIN}:{SCRIPT}": self.body}
        for name, rec in receipts.items():
            if rec is not None:
                shown[f"tip:receipts/{attempt}/{name}.json"] = json.dumps(rec)

        shown.update({f"tip:{p}": json.dumps(rec) for p, rec in self.others.items()})

        def git(*args, binary=False):
            if args[0] == "grep":
                hits = [p for p, rec in self.others.items() if CAND in json.dumps(rec)]
                return (0, "\n".join(f"tip:{p}" for p in hits)) if hits else (1, "")
            if args[0] == "ls-tree":
                return 0, "\n".join(f"receipts/{RECIPE}/{a}" for a in self.attempts)
            return (0, shown[args[1]]) if args[1] in shown else (128, "missing")

        fields = {"recipe": RECIPE, "attempt": attempt, "pin": PIN, **ev, **self.fields}
        return rr.judge(
            {f"preflight_recheck_{k}": v for k, v in fields.items() if v},
            self.verdict, candidate=CAND, base=BASE, inputs=self.inputs, output_hashes={"wikidata": HASH},
            sections=self.sections, git=git, changed=lambda a, b: self.changed, classify=rp.classify_paths,
            on_master=lambda s: self.on_master, bundle=lambda c, p: (raw, self.sidecar or sha(raw)), tip="tip",
            ratio_ci=rp.paired_ratio_ci,
        )


class Judge(unittest.TestCase):
    def refused(self, why, **changes):
        case = Case()
        for k, v in changes.items():
            setattr(case, k, v)
        with self.assertRaisesRegex(rr.Refused, why):
            case.judge()

    def sample(self, why, n=5, batch=1, **fields):
        records = batches()
        records[batch]["samples"][n].update(fields)
        self.refused(why, records=records)

    def test_a_cleared_recheck_is_reported_with_its_interval(self):
        got = Case().judge()
        self.assertEqual((got["corpus"], got["threads"], got["rounds"]), ("wikidata", 2, 320))
        self.assertLessEqual(got["wall_lo95"], 1.0)
        self.assertLess(got["wall_hi95"], 1.005)
        self.assertEqual(got["authorised_by"], "one recheck")

    def test_any_loss_beyond_noise_stands_however_small(self):
        self.refused("STANDS", records=batches(ratio=1.004))
        self.refused("STANDS", records=batches(ratio=1.03))

    def test_a_wide_interval_is_unresolved_even_when_it_spans_one(self):
        self.refused("UNRESOLVED", records=batches(spread=0.12))

    def test_the_preflight_must_be_a_valid_fail_on_one_primary_cell(self):
        self.refused("not a recorded VALID FAIL", verdict={**VERDICT, "recorded_outcome": "VALID PASS"})
        self.refused("not a recorded VALID FAIL", verdict={**VERDICT, "recorded_outcome": ""})
        self.refused("not valid", verdict={**VERDICT, "valid": False})
        self.refused("has 2", verdict=verdict(wikidata_8=1.03))
        self.refused("has 2", verdict=verdict(text_8=1.03))
        self.refused("no primary regression", verdict=verdict(wikidata_2=1.0))
        self.refused("secondary", verdict=verdict(random_8=1.2))
        self.refused("memory", verdict={**VERDICT, "memory_failures": ["x"]})
        self.refused("recovery", verdict={**VERDICT, "recovery_failures": ["x"]})

    def test_only_the_owners_exact_authorisation_counts(self):
        self.refused("no owner decision", sections=[])
        for wrong in (line(cand="9" * 40), line(base="9" * 40), line(cell="wikidata:4"), line(cell="text:2"),
                      line(recipe=RECIPE + "-b"), line().replace("recheck", "waiver")):
            self.refused("no owner decision", sections=[("x", wrong)])

    def test_the_registration_must_be_the_preflights_cell(self):
        def edit(**measure):
            p = plan()
            p["measure"].update(measure)
            return p

        self.refused("candidate and base", plan=plan(cand="9" * 40))
        self.refused("candidate and base", plan=plan(base="9" * 40))
        self.refused("placement or settle", plan=edit(args=rr.AB_ARGS[2:]))
        self.refused("builds something else", plan=edit(prepare=[*rr.PREPARE, "--features", "x"]))
        self.refused("threads", plan=edit(threads=[2, 4]))
        self.refused("file alone", plan=edit(files={"corpora/wikidata.bz2": "0" * 64}))
        self.refused("file alone", plan=edit(files={"corpora/wikidata.bz2": CORPUS_SHA, "corpora/text.bz2": CORPUS_SHA}))
        self.refused("one script", plan=edit(arms=[f"candidate@{SCRIPT}", "base@other.sh"]))
        self.refused("one script", plan=edit(arms=[f"base@{SCRIPT}", f"candidate@{SCRIPT}"]))
        self.refused("at least 320", plan={**plan(), "batches": 3})
        self.refused("unreadable registration", plan={"roles": {}})
        self.refused("archived plan", archived=edit(note="changed"))

    def test_the_run_must_be_registered_on_master_on_the_candidates_source(self):
        self.refused("not on master", on_master=False)
        for path in ("src/open/dense.rs", "Cargo.lock", "examples/ab.rs", ".just/other.just", "build.rs"):
            self.refused("changes release inputs", changed=["Justfile", path])
        self.refused("does not build the preflight's base", body=script("9" * 40))
        self.refused("more than once", body=script() + b"BASE=" + b"9" * 40 + b"\n")
        self.refused("more than once", body=script() + b"export BASE=$1\n")

    def test_one_complete_attempt(self):
        first = f"20261230T115953Z-{PIN[:12]}"
        self.refused("one attempt", attempts=[first, f"20261230T150000Z-{PIN[:12]}"])
        self.refused("one attempt", fields={"attempt": f"{RECIPE}/another"})
        self.refused("no ended receipt", receipts={"ended": None})
        self.refused("cleanly", receipts={"ended": {"exit": 1}})
        self.refused("cleanly", receipts={"ended": {"outcome": "failed"}})
        self.refused("another commit", receipts={"started": {"pin": "9" * 40}})
        self.refused("wrong machine", receipts={"started": {"host": "AMD EPYC"}})
        self.refused("final evidence", receipts={"evidence": {"completeness": "partial"}})
        self.refused("final evidence", receipts={"evidence": {"sha256": "0" * 64}})
        for field in rr.FIELDS:
            self.refused(f"missing {field}", fields={field: ""})

    def test_a_second_recipe_on_the_cell_refuses_authorised_or_not(self):
        second = line(recipe=RECIPE + "-b")
        self.refused("decisions name", sections=[("one", line()), ("two", second)])
        self.refused("decisions name", sections=[("both", f"{line()}\n{second}")])
        path = f"receipts/{RECIPE}-b/20261231T000000Z-{PIN[:12]}/started.json"
        pair = {"candidate": CAND, "baseline": BASE}
        self.refused(f"{RECIPE}-b also ran", others={path: {"roles": pair}})
        self.refused("not an object", others={path: [CAND]})
        for allowed in ({"roles": {**pair, "baseline": "9" * 40}}, {"args": CAND}):
            case = Case()
            case.others = {path: allowed}
            case.judge()

    def test_the_archive_must_match_its_digests_and_compiler(self):
        self.refused("SHA-256", sidecar="0" * 64)
        self.refused("another compiler", tar={"toolchain": "rustc 1.98.0"})
        self.refused("missing batch-0002", tar={"drop": ("batch-0002.json",)})
        self.refused("batch-0002 does not match its digest", tar={"alter": "batch-0002.sha256"})
        self.refused("missing batch-0002", tar={"drop": ("batch-0002.sha256",)})
        for change, why in (
            (lambda b: b["machine"]["env"].update(cpus=4), "topology"),
            (lambda b: b["machine"]["files"].update({"corpora/wikidata.bz2": "0" * 64}), "another corpus"),
            (lambda b: b["machine"]["executables"].update({SCRIPT: "0" * 64}), "registered one"),
            (lambda b: b["machine"]["executables"].update({"target/release/examples/ab": "0" * 64}), "binary changed"),
            (lambda b: b["identity"].update(pin="9" * 40), "not of this attempt"),
            (lambda b: b.update(index=0), "not of this attempt"),
            (lambda b: b.pop("machine"), "malformed"),
        ):
            records = batches()
            change(records[2])
            self.refused(why, records=records)

    def test_every_sample_is_checked(self):
        self.sample("failed", err="crc")
        self.sample("failed", termination="timeout")
        self.sample("not the preflight's", hash="0" * 16)
        self.sample("bad wall", wall=0)
        self.sample("bad wall", wall=float("inf"))
        self.sample("bad wall", wall=True)
        self.sample("unregistered cell", threads=4)
        self.sample("unregistered cell", file="corpora/text.bz2")
        self.sample("unregistered arm", arm=f"other@{SCRIPT}")
        self.sample("unregistered arm", arm="base@other.sh")
        self.sample("unregistered round", round=0)
        self.sample("repeated", round=80)
        records = batches()
        del records[1]["samples"][3]
        self.refused("not 320 pairs", records=records)

    def test_order_must_be_balanced(self):
        self.sample("once in turn", n=0, position=1)
        records = copy.deepcopy(batches())
        for s in records[0]["samples"][:16]:
            s["position"] = int(s["arm"].startswith("base"))
        for s in records[1]["samples"][:2]:
            s["position"] ^= 1
        self.refused("not balanced", records=records)

    def test_a_text_loss_outside_the_envelope_still_refuses(self):
        # (one failing cell, so another primary loss cannot reach the decision; this is the backstop)
        cells = {**VERDICT["cells"], "text:8": {**VERDICT["cells"]["text:8"], "wall_ratio": 1.03, "wall_lo95": 1.01}}
        pairs = [(0.1199, 0.12), (0.1201, 0.12)] * 160
        with self.assertRaisesRegex(rr.Refused, "in place"):
            rr.decide(pairs, ("wikidata", 2), {"cells": cells}, rp.paired_ratio_ci)


class Gate(unittest.TestCase):
    """The whole gate over a scratch repository with a real evidence branch."""

    def test_verify_release_reads_the_recheck_and_nothing_less(self):
        with tempfile.TemporaryDirectory() as td:
            repo = fx.ScratchRepo(Path(td))
            base = repo.v0517_sha
            repo.write("src/open/dense.rs", "// fused\n")
            cand = repo.commit("perf: fused constructor")
            inputs = fx.DEFAULT_INPUTS_TXT + f"corpus_wikidata_sha256={CORPUS_SHA}\n"
            tar, _ = fx.build_tarball_bytes(
                rows=fx.make_paired_rows(rounds=12, wall_ratios={("wikidata", 2): 1.03}), candidate_sha=cand,
                base_sha=base, inputs_txt=inputs, extra_files={"outcome.txt": b"VALID FAIL: wikidata 2T\n"},
            )
            bundle = "release-preflight/p.tar.gz"
            ev, digest = repo.publish_evidence(bundle, tar)
            common = dict(candidate_sha=cand, base_sha=base, ev_commit=ev, bundle_path=bundle, sha256=digest,
                          recalibration_commit=cand)
            repo.write_preflight_delta("2026-12-30-a-preflight-fail.md", **common)
            res = rp.verify_release(repo.work, candidate=cand)
            self.assertFalse(res["allowed"], res)

            p, body = plan(cand, base), script(base)
            repo.write(f"bench/cooperative/{RECIPE}.json", json.dumps(p))
            repo.write(SCRIPT, body)
            repo.write("Justfile", "import '.just/x.just'\n")
            pin = repo.commit("register the recheck")

            def run(ratio, stamp):
                recipe_dir = f"{RECIPE}/{stamp}-{pin[:12]}"
                raw = tarball(p, batches(pin, ratio, body=body))
                commit, digest = repo.publish_evidence(f"{recipe_dir}-batch-0003.tar.gz", raw)
                rec = {"evidence_commit": commit, "bundle": f"{recipe_dir}-batch-0003.tar.gz", "sha256": digest}
                for name, value in (
                    ("started", {"host": "Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz", "pin": pin}),
                    ("ended", {"exit": 0, "outcome": "passed", "pin": pin}),
                    ("evidence", {**rec, "completeness": "final", "head": pin}),
                ):
                    repo.publish_evidence(f"receipts/{recipe_dir}/{name}.json", json.dumps(value).encode(), omit_sidecar=True)
                fields = {"recipe": RECIPE, "attempt": recipe_dir, "pin": pin, **rec}
                return [f"  - `preflight_recheck_{k}`: `{v}`" for k, v in fields.items()]

            lines = run(1.0, "20261230T115953Z")
            repo.write_preflight_delta("2026-12-30-b-recheck.md", **common, extra_lines=lines)
            res = rp.verify_release(repo.work, candidate=cand)
            self.assertFalse(res["allowed"], res)
            self.assertIn("no owner decision", res["reason"])

            decision = (
                "# Decisions\n\n## 2026-12-30: one recheck\n\n- **Source:** Louis.\n- **Observed:** 2026-12-30.\n"
                f"- `{line(cand, base)}`\n\n"
            )
            repo.write("docs/journal/decisions.md", decision)
            repo.commit("docs: a decision without the owner's words")
            self.assertFalse(rp.verify_release(repo.work, candidate=cand)["allowed"])
            repo.write("docs/journal/decisions.md", decision + "> One recheck. No waiver.\n")
            repo.commit("docs: the owner's decision")
            res = rp.verify_release(repo.work, candidate=cand)
            self.assertTrue(res["allowed"], res["reason"])
            self.assertEqual(res["mode"], "verified-i9-recheck")
            self.assertIn("VALID FAIL", res["reason"])

            # §5c still binds, and so does a second attempt, whatever it read.
            repo.write_preflight_delta("2026-12-30-c-recheck.md", **{**common, "recalibration": "pending"}, extra_lines=lines)
            self.assertFalse(rp.verify_release(repo.work, candidate=cand)["allowed"])
            repo.write_preflight_delta("2026-12-30-d-recheck.md", **common, extra_lines=lines)
            self.assertTrue(rp.verify_release(repo.work, candidate=cand)["allowed"])
            self.assertFalse(rp.verify_release(repo.work, candidate=cand, fetch=False)["allowed"])
            run(1.0, "20261230T160000Z")
            # (the second attempt is published, but the evidence branch cannot be fetched to see it)
            real = rp._git

            def offline(where, *args, **kw):
                return (1, "offline") if args[0] == "fetch" and "evidence" in args[-1] else real(where, *args, **kw)

            with unittest.mock.patch.object(rp, "_git", offline):
                res = rp.verify_release(repo.work, candidate=cand)
            self.assertFalse(res["allowed"])
            self.assertIn("fresh evidence branch", res["reason"])
            res = rp.verify_release(repo.work, candidate=cand)
            self.assertFalse(res["allowed"])
            self.assertIn("one attempt", res["reason"])


if __name__ == "__main__":
    unittest.main()
