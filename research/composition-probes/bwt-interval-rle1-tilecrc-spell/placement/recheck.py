"""Run the same two disturbance families as differential.py, one binary at a time.

Use checksummed inputs and stock outcomes retained from the first
untimed prototype. Every tested binary, including S and B, runs anew.
"""
import argparse
import json

from differential import outcome
from measure import ARMS, HERE, OUT, RESULTS, STAGE, digest, executable, read_rows, writer

ALL = (*ARMS, "Q-audit-dev")
SOURCE = HERE / "results" / "initial"


def prepare(arms):
    for arm in arms:
        sha = digest(executable(arm))
        for tiny in (False, True):
            name = "differential-small.tsv" if tiny else "differential.tsv"
            subdir = "mixed" if tiny else "full"
            paths = {p.stem: p for sub in ("valid", "malformed", subdir)
                     for p in (OUT / "edges" / sub).glob("*.bz2")}
            result = []
            for ref in read_rows(SOURCE / name):
                path = paths[ref["case"]]
                assert digest(path) == ref["input_sha256"]
                answer, width, count = outcome(arm, path)
                assert answer == ref["outcome"], (arm, path, answer, ref["outcome"])
                result.append([ref["case"], width, count])
                if len(result) % 80 == 0:
                    print(arm, name, len(result), flush=True)
            assert len(result) == 323 and digest(executable(arm)) == sha
            with (STAGE / (sha + "-" + name + ".json")).open("x") as f:
                json.dump(dict(reference=digest(SOURCE / name), rows=result), f)
            print(arm, name, "exact", flush=True)


def collect():
    for name in ("differential-small.tsv", "differential.tsv"):
        rows = read_rows(SOURCE / name)
        for arm in ALL:
            path = STAGE / (digest(executable(arm)) + "-" + name + ".json")
            result = json.loads(path.read_text())
            assert result["reference"] == digest(SOURCE / name)
            for (case, width, count), row in zip(result["rows"], rows, strict=True):
                assert case == row["case"]
                if arm in ARMS:
                    row[arm] = width
                else:
                    row["audit_programs"] = count
        active = sum(row["audit_programs"] not in ("-", 0) for row in rows)
        errors = sum(row["outcome"].startswith("error ") for row in rows)
        assert len(rows) == 323 and errors > 220
        assert active == 0 if "small" in name else active >= 8
        print(name, len(rows), errors, active)
        with (RESULTS / name).open("x") as f:
            w = writer(f, list(rows[0]))
            w.writerows(rows)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    mode = p.add_mutually_exclusive_group(required=True)
    mode.add_argument("--prepare", nargs="+", choices=ALL)
    mode.add_argument("--collect", action="store_true")
    opt = p.parse_args()
    prepare(opt.prepare) if opt.prepare else collect()
