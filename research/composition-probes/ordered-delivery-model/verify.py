"""Offline verification. No decoder invocations, network, target writes or fitted updates."""
import gzip
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile

from build import TAG
from collect import git
from diagnostics import diagnostic, report
from fixtures import DATA, sha
from history import history
from predict import forecast
from score import prospective, retrospective
from sensitivity import stress

FREEZE = "0b65dd1044927168185a9fb078b645e277fd29ff"
OUTCOME = "40285476b6b26ec37824fa02aeb9fb6abb65e9a9"
HERE = Path(__file__).resolve().parent


def verify():
    if not __debug__:
        raise RuntimeError("verification needs Python assertions")
    assert HERE == Path.cwd()
    assert git("rev-parse", "v0.5.42^{}") == TAG
    assert git("rev-parse", OUTCOME + "^") == FREEZE
    assert not git("ls-tree", FREEZE, "--", "data/test.jsonl.gz")
    for rev, paths in [(FREEZE, ["data/train.jsonl.gz", "data/shapes.json", "forecast.json",
                                  "fit.json", "history.json", "history-scores.json", "PLAN.md",
                                  "FREEZE.md", "build.py", "probe.rs", "dose_model.rs", "model.py",
                                  "collect.py", "score.py", "history.py", "fixtures.py", "events.py",
                                  "predict.py"]),
                       (OUTCOME, ["data/test.jsonl.gz", "test-scores.json", "errors.tsv"])]:
        assert not git("diff","--name-only",rev,"--",*paths)
    with gzip.open(DATA / "train.jsonl.gz", "rt") as f:
        train = json.loads(next(f))
    with gzip.open(DATA / "test.jsonl.gz", "rt") as f:
        test = json.loads(next(f))
    assert train["binaries"] == test["binaries"] and test["commit"] == FREEZE
    assert test["forecast"] == sha(Path("forecast.json").read_bytes())
    assert train["start"] < test["start"]
    assert train["cpu_max"] == test["cpu_max"] == "400000 100000"
    print("freeze and run provenance OK", flush=True)
    sp.run([sys.executable, "-m", "unittest", "-q", "test_model"], check=True)

    def check(name, obj):
        # JSON object keys are strings even for numeric thread counts.
        assert json.loads(Path(name+".json").read_text()) == json.loads(json.dumps(obj)), name
        print(name, "OK", flush=True)

    check("history", history())
    check("history-scores", retrospective())
    check("sensitivity", {k:stress(k) for k in "DJ"})
    predictions, fit = forecast()
    check("forecast", predictions)
    check("fit", fit)
    check("test-scores", prospective())
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        for name in ("data","test-scores.json","forecast.json"):
            (folder/name).symlink_to(HERE/name)
        try:
            os.chdir(folder)
            for split in ("train","test"):
                diagnostic(split)
            report()
            for tab in folder.glob("*.tsv"):
                assert tab.read_bytes() == (HERE/tab.name).read_bytes(), tab.name
        finally:
            os.chdir(HERE)
    print("all timing panels and trace reports OK")


if __name__ == "__main__":
    verify()
